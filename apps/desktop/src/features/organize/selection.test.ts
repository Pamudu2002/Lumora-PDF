import { describe, expect, it } from "vitest";
import { clickPage, pageRanges, selectAll, selectPages, staysPut } from "./selection";

const PLAIN = { shift: false, ctrl: false };

describe("clickPage", () => {
  it("selects only the page that was clicked", () => {
    expect(clickPage(selectPages([1, 2]), 4, PLAIN)).toEqual({ pages: [4], anchor: 4 });
  });

  it("adds and removes pages with Ctrl", () => {
    const added = clickPage(selectPages([4]), 1, { ...PLAIN, ctrl: true });
    expect(added.pages).toEqual([1, 4]);
    expect(clickPage(added, 4, { ...PLAIN, ctrl: true }).pages).toEqual([1]);
  });

  it("selects a range from the page clicked before, in both directions", () => {
    const start = clickPage(selectPages([]), 3, PLAIN);
    const down = clickPage(start, 5, { ...PLAIN, shift: true });
    expect(down.pages).toEqual([3, 4, 5]);
    expect(clickPage(down, 1, { ...PLAIN, shift: true }).pages).toEqual([1, 2, 3]);
  });

  it("adds a range with Ctrl and Shift", () => {
    const start = { pages: [0, 6], anchor: 6 };
    expect(clickPage(start, 8, { shift: true, ctrl: true }).pages).toEqual([0, 6, 7, 8]);
  });
});

it("selects every page, or none of an empty document", () => {
  expect(selectAll(3).pages).toEqual([0, 1, 2]);
  expect(selectAll(0).pages).toEqual([]);
});

it("knows when a move changes nothing", () => {
  expect(staysPut([2, 3], 2)).toBe(true);
  expect(staysPut([2, 3], 3)).toBe(true);
  expect(staysPut([2, 3], 4)).toBe(true);
  expect(staysPut([2, 3], 5)).toBe(false);
  // Pages apart from each other always come together.
  expect(staysPut([1, 3], 3)).toBe(false);
});

it("writes pages as ranges", () => {
  expect(pageRanges([0, 1, 2, 4, 6, 7])).toBe("1-3, 5, 7-8");
  expect(pageRanges([])).toBe("");
});
