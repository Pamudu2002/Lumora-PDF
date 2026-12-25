import { describe, expect, it } from "vitest";
import {
  cellBox,
  dropLine,
  dropPosition,
  layoutGrid,
  pagesBetween,
  pagesInBox,
  pictureSize,
} from "./gridLayout";

const grid = layoutGrid(20, 1200, 146);
const middleOf = (page: number) => {
  const { left, top, width, height } = cellBox(grid, page);
  return { x: left + width / 2, y: top + height / 2 };
};

it("fits as many columns as there is room for, and at least one", () => {
  expect(grid.columns).toBe(6);
  expect(layoutGrid(20, 1200, 232).columns).toBeLessThan(grid.columns);
  expect(layoutGrid(20, 60, 146).columns).toBe(1);
});

it("keeps every cell inside the width", () => {
  for (const width of [200, 640, 1200, 2400]) {
    const wide = layoutGrid(20, width, 146);
    const last = cellBox(wide, wide.columns - 1);
    expect(cellBox(wide, 0).left).toBeGreaterThanOrEqual(0);
    expect(last.left + last.width).toBeLessThanOrEqual(width);
  }
});

it("keeps the shape of a page, whatever its size", () => {
  const wide = pictureSize(grid, { widthPt: 1000, heightPt: 500 });
  expect(wide).toEqual({ width: 146, height: 73 });
  expect(pictureSize(grid, { widthPt: 10, heightPt: 5000 }).height).toBe(grid.cellHeight);
  expect(pictureSize(grid, { widthPt: 0, heightPt: 0 }).width).toBeGreaterThan(8);
});

it("finds the pages between two heights", () => {
  const second = cellBox(grid, 6).top;
  expect(pagesBetween(grid, 0, second - 1)).toEqual([0, 1, 2, 3, 4, 5]);
  expect(pagesBetween(grid, second, 100_000).at(-1)).toBe(19);
  expect(pagesBetween(grid, -500, -100)).toEqual([]);
});

it("finds the pages a rectangle touches", () => {
  const from = middleOf(1);
  const to = middleOf(8);
  const box = { left: from.x, top: from.y, width: to.x - from.x, height: to.y - from.y };
  expect(pagesInBox(grid, box)).toEqual([1, 2, 7, 8]);
});

describe("dropping", () => {
  it("goes in front of the page whose left half is under the pointer", () => {
    const { x, y } = middleOf(8);
    expect(dropPosition(grid, x - 5, y)).toBe(8);
    expect(dropPosition(grid, x + 5, y)).toBe(9);
  });

  it("goes to the end below or after the last page", () => {
    expect(dropPosition(grid, 5000, 5000)).toBe(20);
    expect(dropPosition(grid, 0, 0)).toBe(0);
  });

  it("shows the line where the pointer is: at the end of a row or the start of the next", () => {
    const atEnd = dropLine(grid, 6, middleOf(5).y);
    const atStart = dropLine(grid, 6, middleOf(6).y);
    expect(atEnd.top).toBe(cellBox(grid, 5).top);
    expect(atEnd.left).toBeGreaterThan(cellBox(grid, 5).left);
    expect(atStart.top).toBe(cellBox(grid, 6).top);
    expect(atStart.left).toBeLessThan(cellBox(grid, 6).left);
  });
});
