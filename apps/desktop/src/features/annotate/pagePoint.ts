import type { Rotation } from "@/features/viewer/layout";
import { boxToContent, contentToBox } from "@/features/viewer/rotation";
import type { Point, Rect } from "@/lib/ipc";

/** Where a page is on screen and how it's shown. */
export interface PageFrame {
  /** The page's size in points, before view rotation. */
  size: { width: number; height: number };
  rotation: Rotation;
  /** CSS px per point. */
  scale: number;
}

/** The point of a page under a window position. `inside` is any element on the page. */
export function pagePoint(
  inside: Element,
  client: { clientX: number; clientY: number },
  { size, rotation, scale }: PageFrame,
): Point {
  const box = (inside.closest("[data-page]") ?? inside).getBoundingClientRect();
  const spot = { x: client.clientX - box.left, y: client.clientY - box.top, w: 0, h: 0 };
  const { x, y } = boxToContent(spot, rotation, size.width * scale, size.height * scale);
  return { x: x / scale, y: y / scale };
}

/** Limits a point to the page. */
export function onPage(p: Point, { size }: PageFrame): Point {
  return {
    x: Math.min(Math.max(p.x, 0), size.width),
    y: Math.min(Math.max(p.y, 0), size.height),
  };
}

/** A direction on screen as a direction on the unrotated page. */
export function screenToPage(by: Point, rotation: Rotation): Point {
  switch (rotation) {
    case 90:
      return { x: by.y, y: -by.x };
    case 180:
      return { x: -by.x, y: -by.y };
    case 270:
      return { x: -by.y, y: by.x };
    default:
      return by;
  }
}

/** A rectangle of a page as it is shown, relative to the page's top-left corner on screen. */
export function shownRect(r: Rect, { size, rotation, scale }: PageFrame): Rect {
  const [w, h] = [size.width * scale, size.height * scale];
  const corner = (x: number, y: number) => contentToBox(x * scale, y * scale, rotation, w, h);
  const [a, b] = [corner(r.x, r.y), corner(r.x + r.width, r.y + r.height)];
  return {
    x: Math.min(a.x, b.x),
    y: Math.min(a.y, b.y),
    width: Math.abs(a.x - b.x),
    height: Math.abs(a.y - b.y),
  };
}
