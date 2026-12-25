import { useEffect } from "react";
import { isTypingTarget } from "@/features/viewer/focus";
import type { OpenDocument } from "@/lib/ipc";
import { useOrganizeStore } from "@/stores/organize";
import { deletePages } from "./pageActions";
import { NO_SELECTION, clickPage, selectAll } from "./selection";

export interface GridKeysOptions {
  columns: number;
  /** The page the keys act on. */
  active: number;
  onActivate: (page: number) => void;
  onOpen: (page: number) => void;
  /** Takes back a drag; returns false when there is none. */
  cancelDrag: () => boolean;
}

/** Where an arrow key, Home or End leads from a page. */
function destination(key: string, page: number, columns: number, count: number): number | null {
  const steps: Partial<Record<string, number>> = {
    ArrowLeft: -1,
    ArrowRight: 1,
    ArrowUp: -columns,
    ArrowDown: columns,
  };
  if (key === "Home") return 0;
  if (key === "End") return count - 1;
  const step = steps[key];
  if (step === undefined) return null;
  const next = page + step;
  return next < 0 || next >= count ? page : next;
}

/**
 * Keys of the page grid. Arrow keys, Home and End pick a page (Shift: a range, Ctrl: without
 * selecting), Space selects it, Enter opens it, Alt with the left or right arrow moves the selected
 * pages, Ctrl+A selects all, Delete deletes and Escape lets go.
 */
export function useGridKeys(doc: OpenDocument, options: GridKeysOptions) {
  const { columns, active, onActivate, onOpen, cancelDrag } = options;
  useEffect(() => {
    const { select, edit } = useOrganizeStore.getState();
    const count = doc.info.pageCount;

    /** Moves the selected pages one place. */
    const shift = (pages: readonly number[], dir: 1 | -1) => {
      const first = pages[0];
      const last = pages.at(-1);
      if (first === undefined || last === undefined) return;
      const before = dir === 1 ? last + 2 : first - 1;
      if (before < 0 || before > count) return;
      void edit(doc.id, { type: "move", pages: [...pages], before }).then((moved) => {
        const now = useOrganizeStore.getState().selections[doc.id]?.pages[0];
        if (moved && now !== undefined) onActivate(now);
      });
    };

    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || isTypingTarget(e.target)) return;
      const selection = useOrganizeStore.getState().selections[doc.id] ?? NO_SELECTION;
      const ctrl = e.ctrlKey || e.metaKey;
      const target = e.target as HTMLElement;
      // Buttons have their own use for these keys.
      const onPages = target === document.body || target.matches("[data-page-grid]");
      const handled = () => {
        if (e.key === "Escape") {
          if (cancelDrag()) return true;
          if (selection.pages.length === 0) return false;
          select(doc.id, NO_SELECTION);
          return true;
        }
        if (e.key === "Delete" && !ctrl && !e.altKey) {
          if (selection.pages.length === 0) return false;
          void deletePages(doc);
          return true;
        }
        if (ctrl && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "a") {
          select(doc.id, selectAll(count));
          return true;
        }
        if (!onPages) return false;
        if (e.altKey) {
          if (ctrl || (e.key !== "ArrowLeft" && e.key !== "ArrowRight")) return false;
          shift(selection.pages, e.key === "ArrowRight" ? 1 : -1);
          return true;
        }
        if (e.key === " ") {
          select(doc.id, clickPage(selection, active, { shift: e.shiftKey, ctrl: !e.shiftKey }));
          return true;
        }
        if (e.key === "Enter") {
          onOpen(active);
          return true;
        }
        const next = destination(e.key, active, columns, count);
        if (next === null) return false;
        onActivate(next);
        if (!ctrl) select(doc.id, clickPage(selection, next, { shift: e.shiftKey, ctrl: false }));
        return true;
      };
      if (handled()) e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [doc, columns, active, onActivate, onOpen, cancelDrag]);
}
