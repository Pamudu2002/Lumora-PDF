import { nextStop, type PlacedField } from "@/lib/formFields";
import { useFormsStore } from "@/stores/forms";
import { DEFAULT_VIEW, useViewerStore } from "@/stores/viewer";

/** Puts the cursor into a field, showing its page first. */
export function focusField(docId: number, { widget }: PlacedField): void {
  const { page, rect } = widget;
  useViewerStore
    .getState()
    .goToPage(docId, page, { x: rect.x, y: rect.y + rect.height / 2, ifHidden: true });
  useFormsStore.getState().requestFocus(docId, widget.id);
}

/** Moves to the field after or before the one the reader was last in. False when there is none. */
export function stepField(docId: number, dir: 1 | -1): boolean {
  const { forms, active } = useFormsStore.getState();
  const form = forms[docId];
  if (!form) return false;
  const from = active?.docId === docId ? active.at : null;
  const { currentPage } = useViewerStore.getState().views[docId] ?? DEFAULT_VIEW;
  const next = nextStop(form, from, dir, currentPage);
  if (next) focusField(docId, next);
  return next !== null;
}
