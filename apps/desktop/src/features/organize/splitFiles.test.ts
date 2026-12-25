import { expect, it } from "vitest";
import { nameSplitFiles } from "./splitFiles";

it("names files after their pages", () => {
  const files = nameSplitFiles(
    [
      { pages: [0, 1, 2], title: null },
      { pages: [3], title: null },
    ],
    "report",
  );
  expect(files.map((f) => f.name)).toEqual(["report pages 1-3", "report page 4"]);
});

it("names files after bookmarks, with a name for the pages in front of the first", () => {
  const files = nameSplitFiles(
    [
      { pages: [0], title: null },
      { pages: [1, 2], title: " Budget " },
    ],
    "report",
  );
  expect(files.map((f) => f.name)).toEqual(["report start", "Budget"]);
});
