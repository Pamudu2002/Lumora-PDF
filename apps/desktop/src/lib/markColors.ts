import type { Color, MarkupStyle } from "@/lib/ipc";

/** Colors offered for highlights. */
export const HIGHLIGHT_COLORS = ["yellow", "green", "blue", "pink", "orange", "purple"] as const;
/** Colors offered for underlines and other lines. */
export const PEN_COLORS = ["penRed", "penBlue", "penGreen", "penBlack"] as const;

export type MarkColor = (typeof HIGHLIGHT_COLORS)[number] | (typeof PEN_COLORS)[number];

/**
 * What is written into the PDF for each color. A PDF needs numbers, not CSS variables; a test keeps
 * these equal to the `--hl-*` and `--pen-*` tokens.
 */
export const MARK_COLOR_VALUES: Record<MarkColor, Color> = {
  yellow: { r: 255, g: 228, b: 92 },
  green: { r: 142, g: 229, b: 155 },
  blue: { r: 142, g: 201, b: 255 },
  pink: { r: 255, g: 158, b: 200 },
  orange: { r: 255, g: 184, b: 107 },
  purple: { r: 201, g: 167, b: 255 },
  penRed: { r: 217, g: 45, b: 32 },
  penBlue: { r: 29, g: 78, b: 216 },
  penGreen: { r: 21, g: 128, b: 61 },
  penBlack: { r: 26, g: 26, b: 26 },
};

/** Background class of a color's swatch. */
export const MARK_COLOR_CLASSES: Record<MarkColor, string> = {
  yellow: "bg-hl-yellow",
  green: "bg-hl-green",
  blue: "bg-hl-blue",
  pink: "bg-hl-pink",
  orange: "bg-hl-orange",
  purple: "bg-hl-purple",
  penRed: "bg-pen-red",
  penBlue: "bg-pen-blue",
  penGreen: "bg-pen-green",
  penBlack: "bg-pen-black",
};

/** The colors that suit a markup style. */
export function colorsFor(style: MarkupStyle): readonly MarkColor[] {
  return style === "highlight" ? HIGHLIGHT_COLORS : PEN_COLORS;
}

/** The named color with this value, if it is one of ours (other programs use any color). */
export function namedColor(color: Color | null): MarkColor | null {
  if (!color) return null;
  const names = [...HIGHLIGHT_COLORS, ...PEN_COLORS];
  // Rounding in the file can move a channel by one step.
  return (
    names.find((name) => {
      const value = MARK_COLOR_VALUES[name];
      return (["r", "g", "b"] as const).every((c) => Math.abs(value[c] - color[c]) <= 1);
    }) ?? null
  );
}
