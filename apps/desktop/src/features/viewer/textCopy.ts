/** Separator copied between pages. */
const PAGE_SEP = "\n\n";

/** The selected part of one text run. */
export interface SelectedPiece {
  span: HTMLElement;
  /** The selected characters of the run: from `start` up to `end`. */
  start: number;
  end: number;
  page: number | null;
}

/** The text-layer runs inside `range`, in reading order. */
export function selectedPieces(range: Range, root: ParentNode): SelectedPiece[] {
  const pieces: SelectedPiece[] = [];
  for (const span of root.querySelectorAll<HTMLElement>("[data-text-layer] [data-sep]")) {
    if (!range.intersectsNode(span)) continue;
    let start = 0;
    let end = span.textContent.length;
    if (span.contains(range.startContainer)) {
      start = range.startContainer === span ? (range.startOffset > 0 ? end : 0) : range.startOffset;
    }
    if (span.contains(range.endContainer)) {
      end = range.endContainer === span ? (range.endOffset > 0 ? end : 0) : range.endOffset;
    }
    if (end <= start) continue;
    const page = span.closest("[data-text-layer]")?.getAttribute("data-text-layer") ?? null;
    pieces.push({ span, start, end, page: page === null ? null : Number(page) });
  }
  return pieces;
}

/**
 * The text of the part of the text layer inside `range`, with line and paragraph breaks restored
 * (the spans are positioned absolutely, so the browser's own copy would run lines together).
 * Returns null when the range holds no text-layer text.
 */
export function textLayerSelection(range: Range, root: ParentNode): string | null {
  let out: string | null = null;
  let lastPage: number | null = null;
  for (const { span, start, end, page } of selectedPieces(range, root)) {
    const piece = span.textContent.slice(start, end);
    if (out === null) out = piece;
    else out += (page === lastPage ? (span.dataset.sep ?? "") : PAGE_SEP) + piece;
    lastPage = page;
  }
  return out;
}
