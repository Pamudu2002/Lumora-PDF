import { expect, it } from "vitest";
import { NO_MARGINS, draggedMargins, isUncropped, withMargin } from "./cropBox";

const LETTER = { widthPt: 612, heightPt: 792 };

it("moves the edges a handle belongs to", () => {
  const corner = draggedMargins(NO_MARGINS, "nw", { x: 30, y: 40 }, LETTER);
  expect(corner).toEqual({ left: 30, top: 40, right: 0, bottom: 0 });
  const other = draggedMargins(corner, "se", { x: -10, y: -20 }, LETTER);
  expect(other).toEqual({ left: 30, top: 40, right: 10, bottom: 20 });
});

it("never leaves the page and always leaves some of it", () => {
  expect(draggedMargins(NO_MARGINS, "w", { x: -50, y: 0 }, LETTER).left).toBe(0);
  const most = draggedMargins({ ...NO_MARGINS, right: 100 }, "w", { x: 9000, y: 0 }, LETTER);
  expect(most.left).toBeLessThan(612 - 100);
  expect(withMargin(NO_MARGINS, "top", 5000, LETTER).top).toBeLessThan(792);
});

it("moves the whole area without changing its size", () => {
  const margins = { left: 50, top: 60, right: 70, bottom: 80 };
  const moved = draggedMargins(margins, "move", { x: 500, y: -500 }, LETTER);
  expect(moved).toEqual({ left: 120, right: 0, top: 0, bottom: 140 });
});

it("knows a crop that keeps everything", () => {
  expect(isUncropped(NO_MARGINS)).toBe(true);
  expect(isUncropped({ ...NO_MARGINS, left: 5 })).toBe(false);
});
