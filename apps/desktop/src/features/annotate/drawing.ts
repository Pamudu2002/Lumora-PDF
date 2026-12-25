// What each drawing tool adds to a page.
import { styledKind, type AnnotationStyle } from "@/lib/annotationStyle";
import type { AnnotationKind, Point, Rect } from "@/lib/ipc";
import { MARK_COLOR_VALUES } from "@/lib/markColors";
import type { Addition } from "@/stores/annotate";
import { boxBetween, snapped, squared } from "./geometry";
import { STAMPS, type StampChoice } from "./tools";

/** Side of a note icon in points. */
export const NOTE_SIZE = 24;
/** Width of a new text box that wasn't drawn with a drag. */
const TEXT_WIDTH = 180;
/** Height of a new built-in stamp. */
const STAMP_HEIGHT = 40;
/** Longest side of a new picture stamp. */
const PICTURE_SIDE = 180;

/** Tools that draw by dragging from one point to another. */
export type DragTool = "square" | "circle" | "line" | "arrow";

/** The shape between two points, for a tool that draws by dragging. */
export function draggedShape(
  tool: DragTool,
  style: AnnotationStyle,
  from: Point,
  to: Point,
  regular: boolean,
): Addition {
  const { color, opacity } = style;
  if (tool === "square" || tool === "circle") {
    const rect = boxBetween(from, regular ? squared(from, to) : to);
    const kind: AnnotationKind = { type: tool, width: 0, fill: null };
    return { kind: styledKind(kind, style), rect, color, opacity };
  }
  const kind: AnnotationKind = {
    type: "line",
    start: from,
    end: regular ? snapped(from, to) : to,
    width: 0,
    startEnding: "none",
    endEnding: "none",
  };
  return { kind: styledKind(kind, style), color, opacity };
}

/** A box of some size around a point, moved so it is on the page. */
export function boxAround(p: Point, width: number, height: number, page: PageBounds): Rect {
  return keepOn({ x: p.x - width / 2, y: p.y - height / 2, width, height }, page);
}

export interface PageBounds {
  width: number;
  height: number;
}

function keepOn(box: Rect, page: PageBounds): Rect {
  const x = Math.min(Math.max(0, box.x), Math.max(0, page.width - box.width));
  const y = Math.min(Math.max(0, box.y), Math.max(0, page.height - box.height));
  return { ...box, x, y };
}

/** Where a note goes when a point is clicked: its bottom-left corner is there. */
export function noteRect(p: Point, page: PageBounds): Rect {
  return keepOn({ x: p.x, y: p.y - NOTE_SIZE, width: NOTE_SIZE, height: NOTE_SIZE }, page);
}

/** Height of a text box for a number of lines. */
export function textHeight(lines: number, style: AnnotationStyle): number {
  return Math.ceil(lines * style.fontSize * 1.2 + 2 * (style.width + 3));
}

/** The first size of a text box: what was dragged, or a default box at the clicked point. */
export function textRect(from: Point, to: Point, style: AnnotationStyle, page: PageBounds): Rect {
  const drawn = boxBetween(from, to);
  const height = Math.max(textHeight(1, style), drawn.height);
  if (drawn.width > 20) return keepOn({ ...drawn, height }, page);
  const width = Math.min(TEXT_WIDTH, Math.max(60, page.width - from.x));
  return keepOn({ x: from.x, y: from.y, width, height: textHeight(1, style) }, page);
}

/** A stamp centered on a point. */
export function placedStamp(
  choice: StampChoice,
  style: AnnotationStyle,
  p: Point,
  page: PageBounds,
): { addition: Addition; imagePath?: string } {
  const { opacity } = style;
  if (choice.type === "picture") {
    const side = Math.min(PICTURE_SIDE, page.width * 0.6, page.height * 0.6);
    const width = choice.aspect >= 1 ? side : side * choice.aspect;
    const rect = boxAround(p, width, width / choice.aspect, page);
    return {
      addition: { kind: { type: "stamp", name: "Image" }, rect, opacity },
      imagePath: choice.path,
    };
  }
  const stamp = STAMPS.find((s) => s.name === choice.name) ?? STAMPS[0];
  const width = Math.min(STAMP_HEIGHT * stamp.aspect, page.width * 0.9);
  const rect = boxAround(p, width, width / stamp.aspect, page);
  const color = MARK_COLOR_VALUES[stamp.color];
  return { addition: { kind: { type: "stamp", name: stamp.name }, rect, color, opacity } };
}
