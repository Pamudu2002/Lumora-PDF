// Which pages are selected in the page grid after a click, a key or a drag.

export interface PageSelection {
  /** Selected pages, in order. */
  pages: readonly number[];
  /** Where a range selected with Shift starts. */
  anchor: number;
}

export const NO_SELECTION: PageSelection = { pages: [], anchor: 0 };

export interface Modifiers {
  shift: boolean;
  /** Ctrl, or Cmd on a Mac. */
  ctrl: boolean;
}

function inOrder(pages: Iterable<number>): number[] {
  return [...new Set(pages)].sort((a, b) => a - b);
}

function range(from: number, to: number): number[] {
  const [first, last] = from < to ? [from, to] : [to, from];
  return Array.from({ length: last - first + 1 }, (_, i) => first + i);
}

/** Selects only `page`; Ctrl adds or removes it, Shift selects everything from the anchor. */
export function clickPage(
  { pages, anchor }: PageSelection,
  page: number,
  { shift, ctrl }: Modifiers,
): PageSelection {
  if (shift) {
    const added = range(anchor, page);
    return { pages: ctrl ? inOrder([...pages, ...added]) : added, anchor };
  }
  if (!ctrl) return { pages: [page], anchor: page };
  const next = pages.includes(page) ? pages.filter((p) => p !== page) : inOrder([...pages, page]);
  return { pages: next, anchor: page };
}

export function selectPages(pages: Iterable<number>): PageSelection {
  const sorted = inOrder(pages);
  return { pages: sorted, anchor: sorted[0] ?? 0 };
}

export function selectAll(pageCount: number): PageSelection {
  return pageCount > 0 ? { pages: range(0, pageCount - 1), anchor: 0 } : NO_SELECTION;
}

/** Whether moving `pages` in front of `before` leaves everything where it is. */
export function staysPut(pages: readonly number[], before: number): boolean {
  const first = pages[0];
  const last = pages.at(-1);
  if (first === undefined || last === undefined) return true;
  const together = last - first + 1 === pages.length;
  return together && before >= first && before <= last + 1;
}

/** Pages as people write them, counting from 1: "1-3, 5". */
export function pageRanges(pages: readonly number[], dash = "-"): string {
  const parts: string[] = [];
  for (let i = 0; i < pages.length; i++) {
    const first = pages[i];
    if (first === undefined) continue;
    let last = first;
    while (pages[i + 1] === last + 1) {
      last += 1;
      i += 1;
    }
    parts.push(first === last ? `${first + 1}` : `${first + 1}${dash}${last + 1}`);
  }
  return parts.join(", ");
}
