import type { AnnotationKind, MarkupStyle } from "@/lib/ipc";

/** Tools that draw shapes, offered in the Shapes menu. */
export type ShapeTool = "square" | "circle" | "line" | "polygon" | "polyLine";
/** Tools with a style of their own. */
export type StyledTool = MarkupStyle | "note" | "freeText" | "ink" | ShapeTool | "arrow" | "stamp";
export type Tool = StyledTool | "eraser";

/** The text markup tools, in toolbar order, with their keyboard shortcuts. */
export const MARKUP_TOOLS = [
  { tool: "highlight", shortcut: "H" },
  { tool: "underline", shortcut: "U" },
  { tool: "strikeOut", shortcut: "K" },
  { tool: "squiggly", shortcut: "G" },
] as const satisfies readonly { tool: MarkupStyle; shortcut: string }[];

export const SHAPE_TOOLS = [
  { tool: "square", shortcut: "R" },
  { tool: "circle", shortcut: "O" },
  { tool: "line", shortcut: "L" },
  { tool: "polygon", shortcut: "Y" },
  { tool: "polyLine", shortcut: "M" },
] as const satisfies readonly { tool: ShapeTool; shortcut: string }[];

const OTHER_TOOLS = [
  { tool: "note", shortcut: "N" },
  { tool: "freeText", shortcut: "T" },
  { tool: "ink", shortcut: "P" },
  { tool: "arrow", shortcut: "A" },
  { tool: "stamp", shortcut: "S" },
  { tool: "eraser", shortcut: "E" },
] as const satisfies readonly { tool: Tool; shortcut: string }[];

export const TOOLS: readonly { tool: Tool; shortcut: string }[] = [
  ...MARKUP_TOOLS,
  ...OTHER_TOOLS,
  ...SHAPE_TOOLS,
];

export function shortcutOf(tool: Tool): string {
  return TOOLS.find((t) => t.tool === tool)?.shortcut ?? "";
}

export function isMarkupTool(tool: Tool | null): tool is MarkupStyle {
  return MARKUP_TOOLS.some((t) => t.tool === tool);
}

/** The annotation type a tool makes. */
export function kindOfTool(tool: StyledTool): AnnotationKind["type"] {
  if (isMarkupTool(tool)) return "markup";
  return tool === "arrow" ? "line" : tool;
}

/** What an annotation is called: the name of the tool that makes it. */
export function nameOfKind(kind: AnnotationKind): StyledTool | "other" {
  if (kind.type === "markup") return kind.style;
  if (kind.type !== "line") return kind.type;
  return kind.startEnding === "none" && kind.endEnding === "none" ? "line" : "arrow";
}

/** The built-in stamps, with the color each is drawn in and its width for a height of 1. */
export const STAMPS = [
  { name: "Approved", color: "penGreen", aspect: 3.4 },
  { name: "Final", color: "penGreen", aspect: 2.5 },
  { name: "Completed", color: "penGreen", aspect: 3.9 },
  { name: "Draft", color: "penBlue", aspect: 2.7 },
  { name: "ForComment", color: "penBlue", aspect: 4.5 },
  { name: "ForPublicRelease", color: "penBlue", aspect: 6 },
  { name: "Confidential", color: "penRed", aspect: 4.6 },
  { name: "NotApproved", color: "penRed", aspect: 4.9 },
  { name: "NotForPublicRelease", color: "penRed", aspect: 7.6 },
  { name: "Void", color: "penRed", aspect: 2.3 },
] as const;

export type StampName = (typeof STAMPS)[number]["name"];

/** The stamp the Stamp tool places: a built-in one, or a picture file. */
export type StampChoice =
  { type: "builtIn"; name: StampName } | { type: "picture"; path: string; aspect: number };
