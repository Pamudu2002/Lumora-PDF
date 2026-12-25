// The area of a page that stays when cropping, as distances from the page's edges in points.
import type { Margins, PageSize, Point } from "@/lib/ipc";

export const NO_MARGINS: Margins = { left: 0, top: 0, right: 0, bottom: 0 };
/** Least that has to stay, in points. */
const MIN_SIDE = 18;
export const MM_PER_POINT = 25.4 / 72;

/** Edges a handle moves: "n", "se" and so on. "move" moves the whole area. */
export type CropHandle = "n" | "s" | "w" | "e" | "nw" | "ne" | "sw" | "se" | "move";
export const CROP_HANDLES = ["n", "s", "w", "e", "nw", "ne", "sw", "se"] as const;

function clamp(value: number, max: number): number {
  return Math.min(Math.max(0, value), Math.max(0, max));
}

/** Changes one margin, leaving some of the page. */
export function withMargin(
  margins: Margins,
  side: keyof Margins,
  value: number,
  size: PageSize,
): Margins {
  const opposite = { left: "right", right: "left", top: "bottom", bottom: "top" } as const;
  const length = side === "left" || side === "right" ? size.widthPt : size.heightPt;
  return { ...margins, [side]: clamp(value, length - margins[opposite[side]] - MIN_SIDE) };
}

/** The margins after dragging a handle by some distance in points. */
export function draggedMargins(
  margins: Margins,
  handle: CropHandle,
  by: Point,
  size: PageSize,
): Margins {
  if (handle === "move") {
    const x = Math.min(Math.max(by.x, -margins.left), margins.right);
    const y = Math.min(Math.max(by.y, -margins.top), margins.bottom);
    return {
      left: margins.left + x,
      right: margins.right - x,
      top: margins.top + y,
      bottom: margins.bottom - y,
    };
  }
  let next = margins;
  if (handle.includes("w")) next = withMargin(next, "left", margins.left + by.x, size);
  if (handle.includes("e")) next = withMargin(next, "right", margins.right - by.x, size);
  if (handle.includes("n")) next = withMargin(next, "top", margins.top + by.y, size);
  if (handle.includes("s")) next = withMargin(next, "bottom", margins.bottom - by.y, size);
  return next;
}

export function isUncropped({ left, top, right, bottom }: Margins): boolean {
  return left + top + right + bottom < 0.5;
}
