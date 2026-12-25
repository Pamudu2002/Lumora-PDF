/** The last change, undo or save started for each document. */
const running = new Map<number, Promise<void>>();

/**
 * Runs a change, undo or save after the ones started before it, so a comment that is still being
 * written to the document is part of the save that follows.
 */
export function inOrder<T>(docId: number, run: () => Promise<T>): Promise<T> {
  const previous = running.get(docId);
  const result = previous ? previous.then(run) : run();
  const settled = result.then(
    () => undefined,
    () => undefined,
  );
  running.set(docId, settled);
  void settled.then(() => {
    if (running.get(docId) === settled) running.delete(docId);
  });
  return result;
}

/** Resolves when nothing is running for a document; undefined when nothing is. */
export function unfinishedEdits(docId: number): Promise<void> | undefined {
  return running.get(docId);
}

/** Takes the focus from the field being typed in, which makes it hand its text to the document. */
export function finishTyping(): void {
  const field = document.activeElement;
  if (field instanceof HTMLTextAreaElement || field instanceof HTMLInputElement) field.blur();
}
