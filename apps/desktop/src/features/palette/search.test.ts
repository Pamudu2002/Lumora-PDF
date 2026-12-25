import { expect, it } from "vitest";
import { searchCommands } from "./search";

const items = ["Zoom in", "Insert a blank page", "Split document", "Find in document"].map(
  (label) => ({ label }),
);
const labels = (query: string) => searchCommands(items, query).map((item) => item.label);

it("keeps the order when nothing is typed", () => {
  expect(labels("  ")).toEqual(items.map((item) => item.label));
});

it("finds commands by the starts of their words, in any order", () => {
  expect(labels("page ins")).toEqual(["Insert a blank page"]);
  expect(labels("xyz")).toEqual([]);
});

it("puts names that start with the text first", () => {
  expect(labels("in")).toEqual(["Insert a blank page", "Zoom in", "Find in document"]);
});

it("ignores case and accents", () => {
  expect(searchCommands([{ label: "Déplacer" }], "DEP")).toHaveLength(1);
});
