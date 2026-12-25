import { describe, expect, it } from "vitest";
import tokens from "@/styles/tokens.css?raw";
import { MARK_COLOR_VALUES, namedColor, type MarkColor } from "./markColors";

describe("markColors", () => {
  it("writes the same colors into PDFs as the design tokens show", () => {
    for (const [name, { r, g, b }] of Object.entries(MARK_COLOR_VALUES)) {
      const token = name.startsWith("pen")
        ? `--pen-${name.slice(3).toLowerCase()}`
        : `--hl-${name}`;
      const hex = [r, g, b].map((c) => c.toString(16).padStart(2, "0")).join("");
      expect(tokens).toContain(`${token}: #${hex};`);
    }
  });

  it("recognizes its own colors after rounding, and no others", () => {
    for (const name of Object.keys(MARK_COLOR_VALUES) as MarkColor[]) {
      const { r, g, b } = MARK_COLOR_VALUES[name];
      expect(namedColor({ r, g: Math.max(0, g - 1), b })).toBe(name);
    }
    expect(namedColor({ r: 1, g: 2, b: 3 })).toBeNull();
    expect(namedColor(null)).toBeNull();
  });
});
