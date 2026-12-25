import type { Rect } from "@/lib/ipc";
import { textWidthAt100px } from "@/lib/measureText";
import { selectedPieces } from "@/features/viewer/textCopy";

/** The marked areas of one page. */
export interface PageRects {
  page: number;
  rects: Rect[];
}

/** The share of a run's width taken by its first `chars` characters, as the text layer draws it. */
function widthShare(text: string, chars: number): number {
  if (chars <= 0) return 0;
  if (chars >= text.length) return 1;
  const whole = textWidthAt100px(text);
  const part = textWidthAt100px(text.slice(0, chars));
  return whole && part ? Math.min(1, part / whole) : chars / text.length;
}

function union(a: Rect, b: Rect): Rect {
  const x = Math.min(a.x, b.x);
  const y = Math.min(a.y, b.y);
  return {
    x,
    y,
    width: Math.max(a.x + a.width, b.x + b.width) - x,
    height: Math.max(a.y + a.height, b.y + b.height) - y,
  };
}

/**
 * The text selected in the text layer as areas in display points: one per line, grouped by page.
 * Worked out from the text runs rather than the screen, so zoom and view rotation don't matter.
 */
export function selectionRects(range: Range, root: ParentNode): PageRects[] {
  const pages: PageRects[] = [];
  for (const { span, start, end, page } of selectedPieces(range, root)) {
    const [x, y, width, height] = (span.dataset.run ?? "").split(" ").map(Number);
    if (x === undefined || y === undefined || !width || !height || page === null) continue;
    const text = span.textContent;
    const from = widthShare(text, start);
    const rect = { x: x + width * from, y, width: width * (widthShare(text, end) - from), height };
    if (!(rect.width > 0)) continue;

    let current = pages.at(-1);
    if (current?.page !== page) {
      current = { page, rects: [] };
      pages.push(current);
    }
    // Runs on the same line become one area, covering the spaces between them.
    const last = current.rects.at(-1);
    if (last && span.dataset.sep !== "\n")
      current.rects[current.rects.length - 1] = union(last, rect);
    else current.rects.push(rect);
  }
  return pages;
}
