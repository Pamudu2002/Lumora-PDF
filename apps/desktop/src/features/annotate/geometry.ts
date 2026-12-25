// Geometry of annotations, in display points (top-left origin, before view rotation).
import type { AnnotationKind, LineEnding, Point, Rect } from "@/lib/ipc";

/** The corners and edges a box is resized by, as compass directions. */
export const HANDLES = ["nw", "n", "ne", "e", "se", "s", "sw", "w"] as const;
export type Handle = (typeof HANDLES)[number];

/** Smallest side of a resized box. */
const MIN_SIDE = 4;

export function boundsOf(points: readonly Point[]): Rect {
  const xs = points.map((p) => p.x);
  const ys = points.map((p) => p.y);
  const min = (v: number[]) => v.reduce((a, b) => Math.min(a, b), Infinity);
  const max = (v: number[]) => v.reduce((a, b) => Math.max(a, b), -Infinity);
  const [x, y] = [min(xs), min(ys)];
  return { x, y, width: max(xs) - x, height: max(ys) - y };
}

/** The box between two opposite corners. */
export function boxBetween(a: Point, b: Point): Rect {
  return boundsOf([a, b]);
}

/** `to`, moved so that `from` and it span a square (for Shift while drawing). */
export function squared(from: Point, to: Point): Point {
  const side = Math.max(Math.abs(to.x - from.x), Math.abs(to.y - from.y));
  return {
    x: from.x + (to.x < from.x ? -side : side),
    y: from.y + (to.y < from.y ? -side : side),
  };
}

/** `to`, turned to the nearest multiple of 45° around `from`. */
export function snapped(from: Point, to: Point): Point {
  const step = Math.PI / 4;
  const angle = Math.round(Math.atan2(to.y - from.y, to.x - from.x) / step) * step;
  const length = Math.hypot(to.x - from.x, to.y - from.y);
  return { x: from.x + Math.cos(angle) * length, y: from.y + Math.sin(angle) * length };
}

/** A box after dragging one of its handles by (`dx`, `dy`). */
export function resizeRect(r: Rect, handle: Handle, dx: number, dy: number, keep: boolean): Rect {
  const [west, east] = [handle.includes("w"), handle.includes("e")];
  const [north, south] = [handle.includes("n"), handle.includes("s")];
  let width = Math.max(MIN_SIDE, r.width + (east ? dx : west ? -dx : 0));
  let height = Math.max(MIN_SIDE, r.height + (south ? dy : north ? -dy : 0));
  if (keep && r.width > 0 && r.height > 0) {
    const [sx, sy] = [width / r.width, height / r.height];
    // An edge sets the size; a corner follows the direction it moved most.
    const factor = handle === "n" || handle === "s" ? sy : handle.length === 1 ? sx : 0;
    const scale = factor || (Math.abs(sx - 1) > Math.abs(sy - 1) ? sx : sy);
    width = r.width * scale;
    height = r.height * scale;
  }
  return {
    x: west ? r.x + r.width - width : r.x,
    y: north ? r.y + r.height - height : r.y,
    width,
    height,
  };
}

function mapPoint(p: Point, from: Rect, to: Rect): Point {
  const along = (v: number, a: number, size: number, b: number, target: number) =>
    size > 0 ? b + ((v - a) / size) * target : b + (v - a);
  return {
    x: along(p.x, from.x, from.width, to.x, to.width),
    y: along(p.y, from.y, from.height, to.y, to.height),
  };
}

/** Every point that makes up a kind, for the ones that are drawn through points. */
export function pointsOf(kind: AnnotationKind): Point[] | null {
  switch (kind.type) {
    case "ink":
      return kind.strokes.flat();
    case "line":
      return [kind.start, kind.end];
    case "polygon":
    case "polyLine":
      return kind.points;
    default:
      return null;
  }
}

function mapKind(kind: AnnotationKind, map: (p: Point) => Point): AnnotationKind {
  switch (kind.type) {
    case "ink":
      return { ...kind, strokes: kind.strokes.map((s) => s.map(map)) };
    case "markup":
      return {
        ...kind,
        rects: kind.rects.map((r) => ({ ...r, ...map({ x: r.x, y: r.y }) })),
      };
    case "line":
      return { ...kind, start: map(kind.start), end: map(kind.end) };
    case "polygon":
    case "polyLine":
      return { ...kind, points: kind.points.map(map) };
    default:
      return kind;
  }
}

/** A drawing or shape stretched from one box to another. */
export function stretched(kind: AnnotationKind, from: Rect, to: Rect): AnnotationKind {
  return mapKind(kind, (p) => mapPoint(p, from, to));
}

export function movedKind(kind: AnnotationKind, by: Point): AnnotationKind {
  return mapKind(kind, (p) => ({ x: p.x + by.x, y: p.y + by.y }));
}

export function movedRect(r: Rect, by: Point): Rect {
  return { ...r, x: r.x + by.x, y: r.y + by.y };
}

/** The box the selection frame is drawn around: the points of a drawing, or the rectangle. */
export function frameOf(annotation: { kind: AnnotationKind; rect: Rect }): Rect {
  const points = pointsOf(annotation.kind);
  return points && points.length > 0 ? boundsOf(points) : annotation.rect;
}

/** A move limited so the box stays on the page. */
export function keptOnPage(by: Point, box: Rect, page: { width: number; height: number }): Point {
  const limit = (d: number, at: number, size: number, max: number) =>
    Math.min(Math.max(d, Math.min(0, -at)), Math.max(0, max - at - size));
  return {
    x: limit(by.x, box.x, box.width, page.width),
    y: limit(by.y, box.y, box.height, page.height),
  };
}

const num = (v: number) => String(Math.round(v * 100) / 100);
const at = (p: Point, scale: number) => `${num(p.x * scale)} ${num(p.y * scale)}`;

/** An SVG path through points as smooth curves; the engine draws saved strokes the same way. */
export function smoothPath(points: readonly Point[], scale: number): string {
  const [first] = points;
  if (!first) return "";
  const point = (i: number) => points[Math.max(0, Math.min(points.length - 1, i))] ?? first;
  let d = `M${at(first, scale)}`;
  if (points.length === 1) return `${d}l0 0`;
  for (let i = 1; i < points.length; i += 1) {
    const [before, from, to, after] = [point(i - 2), point(i - 1), point(i), point(i + 1)];
    const a = { x: from.x + (to.x - before.x) / 6, y: from.y + (to.y - before.y) / 6 };
    const b = { x: to.x - (after.x - from.x) / 6, y: to.y - (after.y - from.y) / 6 };
    d += `C${at(a, scale)} ${at(b, scale)} ${at(to, scale)}`;
  }
  return d;
}

/** An SVG path along straight lines. */
export function straightPath(points: readonly Point[], scale: number, closed: boolean): string {
  if (points.length === 0) return "";
  return `M${points.map((p) => at(p, scale)).join("L")}${closed ? "Z" : ""}`;
}

/** Distance from a point to the segment between `a` and `b`. */
function toSegment(p: Point, a: Point, b: Point): number {
  const [dx, dy] = [b.x - a.x, b.y - a.y];
  const length = dx * dx + dy * dy;
  const t =
    length === 0 ? 0 : Math.max(0, Math.min(1, ((p.x - a.x) * dx + (p.y - a.y) * dy) / length));
  return Math.hypot(p.x - a.x - dx * t, p.y - a.y - dy * t);
}

/** Whether the segments `a`–`b` and `c`–`d` cross. */
function crossing(a: Point, b: Point, c: Point, d: Point): boolean {
  const side = (p: Point, q: Point, r: Point) =>
    Math.sign((q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x));
  return side(a, b, c) * side(a, b, d) < 0 && side(c, d, a) * side(c, d, b) < 0;
}

/** Whether a stroke passes within `reach` of the segment between two points. */
export function strokeHit(stroke: readonly Point[], a: Point, b: Point, reach: number): boolean {
  return stroke.some((p, i) => {
    if (toSegment(p, a, b) <= reach) return true;
    const next = stroke[i + 1];
    if (!next) return false;
    return (
      toSegment(a, p, next) <= reach || toSegment(b, p, next) <= reach || crossing(a, b, p, next)
    );
  });
}

/** Drops points that don't change a line's shape by more than `tolerance` (Douglas-Peucker). */
function simplified(points: readonly Point[], tolerance: number): Point[] {
  const keep = new Set([0, points.length - 1]);
  const ranges: [number, number][] = [[0, points.length - 1]];
  for (let range = ranges.pop(); range; range = ranges.pop()) {
    const [from, to] = range;
    const [a, b] = [points[from], points[to]];
    if (!a || !b) continue;
    let [far, index] = [tolerance, -1];
    for (let i = from + 1; i < to; i += 1) {
      const p = points[i];
      const distance = p ? toSegment(p, a, b) : 0;
      if (distance > far) [far, index] = [distance, i];
    }
    if (index < 0) continue;
    keep.add(index);
    ranges.push([from, index], [index, to]);
  }
  return points.filter((_, i) => keep.has(i));
}

/** Evens out the jitter of a hand-drawn stroke and drops the points it doesn't need. */
export function smoothStroke(points: readonly Point[]): Point[] {
  const spaced = points.filter((p, i) => {
    const last = points[i - 1];
    return !last || p.x !== last.x || p.y !== last.y;
  });
  let current = spaced;
  for (let pass = 0; pass < 2; pass += 1) {
    const source = current;
    current = source.map((p, i) => {
      const [a, b] = [source[i - 1], source[i + 1]];
      if (!a || !b) return p;
      return { x: (a.x + 2 * p.x + b.x) / 4, y: (a.y + 2 * p.y + b.y) / 4 };
    });
  }
  return simplified(current, 0.2);
}

/** Size of the shape at a line's end. */
export function endingSize(width: number): number {
  return Math.max(width * 4, 8);
}

/** The outline of a line ending at `tip`, where `from` is the line's other end. */
export function endingShape(
  ending: LineEnding,
  tip: Point,
  from: Point,
  width: number,
): { points: Point[]; closed: boolean } | null {
  const size = endingSize(width);
  const half = size / 2;
  const length = Math.hypot(tip.x - from.x, tip.y - from.y);
  const [ux, uy] = length > 0 ? [(tip.x - from.x) / length, (tip.y - from.y) / length] : [1, 0];
  const p = (along: number, side: number): Point => ({
    x: tip.x + ux * along - uy * side,
    y: tip.y + uy * along + ux * side,
  });
  switch (ending) {
    case "none":
      return null;
    case "openArrow":
    case "closedArrow":
      return {
        points: [p(-size, half), p(0, 0), p(-size, -half)],
        closed: ending === "closedArrow",
      };
    case "reverseOpenArrow":
    case "reverseClosedArrow":
      return {
        points: [p(size, half), p(0, 0), p(size, -half)],
        closed: ending === "reverseClosedArrow",
      };
    case "butt":
      return { points: [p(0, half), p(0, -half)], closed: false };
    case "slash":
      return { points: [p(half / 2, half), p(-half / 2, -half)], closed: false };
    case "diamond":
      return { points: [p(half, 0), p(0, half), p(-half, 0), p(0, -half)], closed: true };
    case "square":
    case "circle":
      // Close enough for a preview while dragging.
      return {
        points: [p(half, half), p(half, -half), p(-half, -half), p(-half, half)],
        closed: true,
      };
  }
}
