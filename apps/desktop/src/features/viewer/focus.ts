/** Moves keyboard focus to a document's pages (the scroll container marked `data-document-view`). */
export function focusDocumentView(docId: number): void {
  document.querySelector<HTMLElement>(`[data-document-view="${docId}"]`)?.focus();
}

/** Widgets that take letters or Delete: text fields, and menus, lists and trees with type-ahead. */
const TYPING_WIDGETS =
  'input:not([type="range"]), textarea, select, [role="menu"], [role="menubar"], [role="listbox"]:not([data-page-grid]), [role="dialog"], [role="alertdialog"], [role="tree"]';
/** Widgets that only take arrow keys, Home and End. */
const ARROW_WIDGETS =
  '[role="tablist"], [role="slider"], [role="radiogroup"], [data-page-grid], input[type="range"]';

function isInside(target: EventTarget | null, widgets: string): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return target.isContentEditable || target.closest(widgets) !== null;
}

/** Whether a key event is meant for a text field, menu or other widget with its own keys. */
export function isWidgetKeyTarget(target: EventTarget | null): boolean {
  return isInside(target, `${TYPING_WIDGETS}, ${ARROW_WIDGETS}`);
}

/** Like {@link isWidgetKeyTarget}, for letters, Delete and Ctrl shortcuts, which tabs and color
 * swatches don't use. */
export function isTypingTarget(target: EventTarget | null): boolean {
  return isInside(target, TYPING_WIDGETS);
}
