import type {
  Annotation,
  AnnotationChanges,
  AnnotationKind,
  Color,
  LineEnding,
  TextAlign,
  TextFont,
} from "@/lib/ipc";
import { frameOf, movedKind, movedRect, pointsOf } from "@/features/annotate/geometry";
import { HIGHLIGHT_COLORS, MARK_COLOR_VALUES, PEN_COLORS, type MarkColor } from "./markColors";

/** How an annotation looks, whatever its type; each type uses some of these. */
export interface AnnotationStyle {
  color: Color;
  /** Background of shapes and text boxes. */
  fill: Color | null;
  /** Line or border width in points. */
  width: number;
  /** 0 to 1. */
  opacity: number;
  font: TextFont;
  fontSize: number;
  align: TextAlign;
  startEnding: LineEnding;
  endEnding: LineEnding;
}

export const DEFAULT_STYLE: AnnotationStyle = {
  color: MARK_COLOR_VALUES.penRed,
  fill: null,
  width: 2,
  opacity: 1,
  font: "sans",
  fontSize: 12,
  align: "left",
  startEnding: "none",
  endEnding: "none",
};

export type StyleField = Exclude<keyof AnnotationStyle, "startEnding" | "endEnding"> | "endings";

/** What can be changed about each type. */
const FIELDS: Record<AnnotationKind["type"], readonly StyleField[]> = {
  markup: ["color", "opacity"],
  note: ["color", "opacity"],
  freeText: ["color", "fill", "font", "fontSize", "align", "width", "opacity"],
  ink: ["color", "width", "opacity"],
  square: ["color", "fill", "width", "opacity"],
  circle: ["color", "fill", "width", "opacity"],
  line: ["color", "width", "endings", "opacity"],
  polygon: ["color", "fill", "width", "opacity"],
  polyLine: ["color", "width", "opacity"],
  stamp: ["opacity"],
  other: [],
};

export function fieldsOf(type: AnnotationKind["type"]): readonly StyleField[] {
  return FIELDS[type];
}

/** The colors offered for a highlight or note, or for lines and text. */
export function colorsFor(kind: "light" | "pen"): readonly MarkColor[] {
  return kind === "light" ? HIGHLIGHT_COLORS : PEN_COLORS;
}

/** The style of an existing annotation. */
export function styleOf({ kind, color, opacity }: Annotation): AnnotationStyle {
  const style = { ...DEFAULT_STYLE, color: color ?? DEFAULT_STYLE.color, opacity };
  switch (kind.type) {
    case "freeText": {
      const { font, fontSize, align, width, fill } = kind;
      return { ...style, font, fontSize, align, width, fill };
    }
    case "square":
    case "circle":
    case "polygon":
      return { ...style, width: kind.width, fill: kind.fill };
    case "ink":
    case "polyLine":
      return { ...style, width: kind.width };
    case "line":
      return {
        ...style,
        width: kind.width,
        startEnding: kind.startEnding,
        endEnding: kind.endEnding,
      };
    default:
      return style;
  }
}

/** A kind with the parts of a style that belong to it. */
export function styledKind(kind: AnnotationKind, style: AnnotationStyle): AnnotationKind {
  const { width, fill, font, fontSize, align, startEnding, endEnding } = style;
  switch (kind.type) {
    case "freeText":
      return { ...kind, font, fontSize, align, width, fill };
    case "square":
    case "circle":
    case "polygon":
      return { ...kind, width, fill };
    case "ink":
    case "polyLine":
      return { ...kind, width };
    case "line":
      return { ...kind, width, startEnding, endEnding };
    default:
      return kind;
  }
}

/** The changes that give an annotation a new style. */
export function styleChanges(
  annotation: Annotation,
  patch: Partial<AnnotationStyle>,
): AnnotationChanges {
  const { color, opacity, ...rest } = patch;
  const changes: AnnotationChanges = {};
  if (color) changes.color = color;
  if (opacity !== undefined) changes.opacity = opacity;
  if (Object.keys(rest).length > 0) {
    changes.kind = styledKind(annotation.kind, { ...styleOf(annotation), ...rest });
  }
  return changes;
}

/** An annotation as it will be after some changes, to show them before the document has them. */
export function withChanges(annotation: Annotation, changes: AnnotationChanges): Annotation {
  const { offset, rect, kind, ...rest } = changes;
  const next: Annotation = { ...annotation, ...rest };
  if (kind) {
    next.kind = kind;
    if (pointsOf(kind)) next.rect = frameOf(next);
  }
  if (rect) next.rect = rect;
  if (offset) {
    next.kind = movedKind(next.kind, offset);
    next.rect = movedRect(next.rect, offset);
  }
  return next;
}

/** WinAnsi characters outside Latin-1: what the standard PDF fonts can show besides it. */
const EXTRA = new Set("€‚ƒ„…†‡ˆ‰Š‹ŒŽ‘’“”•–—˜™š›œžŸ");

/** Characters a text box can't show yet; the page shows "?" for them. */
export function unsupportedCharacters(text: string): string[] {
  const found = new Set<string>();
  for (const c of text) {
    const code = c.codePointAt(0) ?? 0;
    const latin = c === "\n" || (code >= 0x20 && code < 0x7f) || (code >= 0xa0 && code <= 0xff);
    if (!latin && !EXTRA.has(c)) found.add(c);
  }
  return [...found];
}

/** Which colors suit an annotation: light ones to put behind text, or pen colors. */
export function paletteOf(kind: AnnotationKind): "light" | "pen" {
  return kind.type === "note" || (kind.type === "markup" && kind.style === "highlight")
    ? "light"
    : "pen";
}
