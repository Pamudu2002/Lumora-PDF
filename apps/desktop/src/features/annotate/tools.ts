import type { MarkupStyle } from "@/lib/ipc";

/** The text markup tools, in toolbar order, with their keyboard shortcuts. */
export const MARKUP_TOOLS = [
  { style: "highlight", shortcut: "H", hint: "annotate.hintHighlight" },
  { style: "underline", shortcut: "U", hint: "annotate.hintUnderline" },
  { style: "strikeOut", shortcut: "K", hint: "annotate.hintStrikeOut" },
  { style: "squiggly", shortcut: "G", hint: "annotate.hintSquiggly" },
] as const satisfies readonly { style: MarkupStyle; shortcut: string; hint: string }[];
