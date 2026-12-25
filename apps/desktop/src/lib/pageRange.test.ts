import { describe, expect, it } from "vitest";
import { parsePageGroups, parsePageRange } from "./pageRange";

describe("parsePageRange", () => {
  it("reads pages and ranges, one-based, without repeats", () => {
    expect(parsePageRange("1-3, 5", 10)).toEqual([0, 1, 2, 4]);
    expect(parsePageRange(" 8 ;2–3, 3 ", 10)).toEqual([7, 1, 2]);
    expect(parsePageRange("10", 10)).toEqual([9]);
  });

  it("rejects pages outside the document and anything that isn't a page", () => {
    for (const text of ["", " , ", "0", "11", "3-2", "1-11", "a", "1-", "-2", "1.5"]) {
      expect(parsePageRange(text, 10)).toBeNull();
    }
  });
});

describe("parsePageGroups", () => {
  it("makes a group of every range, which may share pages", () => {
    expect(parsePageGroups("1-3; 3, 5–6", 6)).toEqual([[0, 1, 2], [2], [4, 5]]);
  });

  it("rejects what isn't a range of the document", () => {
    for (const text of ["", "1-7", "2-1", "x"]) expect(parsePageGroups(text, 6)).toBeNull();
  });
});
