import type { TextFont } from "./ipc";

/** Fonts as wide as the standard PDF ones, so lines break in the same places. */
export const PDF_FONTS: Record<TextFont, string> = {
  sans: "Arial, Helvetica, sans-serif",
  serif: '"Times New Roman", Times, serif',
  mono: '"Courier New", Courier, monospace',
};
