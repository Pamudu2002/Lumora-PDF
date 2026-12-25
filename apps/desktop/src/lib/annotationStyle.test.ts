import { describe, expect, it } from "vitest";
import type { Annotation } from "@/lib/ipc";
import {
  DEFAULT_STYLE,
  styleChanges,
  styleOf,
  unsupportedCharacters,
  withChanges,
} from "./annotationStyle";

const line: Annotation = {
  id: "1.0",
  page: 0,
  kind: {
    type: "line",
    start: { x: 10, y: 10 },
    end: { x: 60, y: 30 },
    width: 3,
    startEnding: "none",
    endEnding: "circle",
  },
  rect: { x: 5, y: 5, width: 60, height: 30 },
  color: { r: 1, g: 2, b: 3 },
  opacity: 0.5,
  contents: "",
  author: null,
  modified: null,
  replyTo: null,
  state: null,
  editable: true,
};

describe("annotation styles", () => {
  it("reads the parts an annotation has", () => {
    expect(styleOf(line)).toEqual({
      ...DEFAULT_STYLE,
      color: { r: 1, g: 2, b: 3 },
      opacity: 0.5,
      width: 3,
      endEnding: "circle",
    });
  });

  it("changes only what was asked for", () => {
    expect(styleChanges(line, { opacity: 1 })).toEqual({ opacity: 1 });
    expect(styleChanges(line, { startEnding: "butt" })).toEqual({
      kind: { ...line.kind, startEnding: "butt" },
    });
  });

  it("moves points along with the rectangle", () => {
    const moved = withChanges(line, { offset: { x: 5, y: -5 } });
    expect(moved.kind).toMatchObject({ start: { x: 15, y: 5 }, end: { x: 65, y: 25 } });
    expect(moved.rect).toEqual({ x: 10, y: 0, width: 60, height: 30 });
  });

  it("finds characters the standard fonts lack", () => {
    expect(unsupportedCharacters("Café – €5\nœuvre")).toEqual([]);
    expect(unsupportedCharacters("漢 and 漢 ✓")).toEqual(["漢", "✓"]);
  });
});
