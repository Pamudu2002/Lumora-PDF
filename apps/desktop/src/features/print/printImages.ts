// Page selection and image URLs for printing. Pages print as whole-page images rendered by the
// engine (`lumora://…/print/…`), see the Decision log entry for task 1.15.
import { parsePageRange } from "@/lib/pageRange";
import { lumoraBase, type PagePoints } from "@/lib/tiles";

/** Print resolution. */
export const PRINT_DPI = 300;
/** Largest edge of a print image in pixels; mirrors `MAX_PAGE_IMAGE_PX` in lumora-engine. */
export const MAX_PRINT_IMAGE_PX = 8192;

/**
 * The render scale × 1000 for printing a page: {@link PRINT_DPI}, lowered for pages so large that
 * the image would exceed {@link MAX_PRINT_IMAGE_PX}.
 */
export function printScaleMilli(size: PagePoints): number {
  const longest = Math.max(size.widthPt, size.heightPt, 1);
  const scale = Math.min(PRINT_DPI / 72, MAX_PRINT_IMAGE_PX / longest);
  return Math.max(1, Math.floor(scale * 1000));
}

/** The URL of a whole page rendered for printing. */
export function printPageUrl(
  p: { docId: number; page: number; scaleMilli: number; rev: number },
  base: string = lumoraBase(),
): string {
  return `${base}print/${p.docId}/${p.page}/${p.scaleMilli}?rev=${p.rev}`;
}

/** Which pages to print. */
export type PageChoice = "all" | "current" | "odd" | "even" | "range";

/**
 * The zero-based pages a choice selects, in print order, or null when a range is invalid.
 * Odd and even count from page 1, as people number pages.
 */
export function selectPages(
  choice: PageChoice,
  pageCount: number,
  currentPage: number,
  rangeText: string,
): number[] | null {
  const all = Array.from({ length: pageCount }, (_, i) => i);
  switch (choice) {
    case "all":
      return all;
    case "current":
      return pageCount > 0 ? [Math.min(Math.max(currentPage, 0), pageCount - 1)] : [];
    case "odd":
      return all.filter((i) => i % 2 === 0);
    case "even":
      return all.filter((i) => i % 2 === 1);
    case "range":
      return parsePageRange(rangeText, pageCount);
  }
}

/** Sheets of paper a job uses: one page per side. */
export function sheetCount(pages: number, copies: number, bothSides: boolean): number {
  return (bothSides ? Math.ceil(pages / 2) : pages) * copies;
}
