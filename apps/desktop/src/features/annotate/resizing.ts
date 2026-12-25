import type { Annotation, AnnotationChanges } from "@/lib/ipc";
import { frameOf, resizeRect, snapped, stretched, type Handle } from "./geometry";
import type { DragState } from "./usePointerDrag";

/** The changes a dragged handle makes. */
export function resized(
  annotation: Annotation,
  handle: Handle,
  { by, shift }: DragState,
): AnnotationChanges {
  const { kind } = annotation;
  const from = frameOf(annotation);
  // Stamps always keep their proportions.
  const to = resizeRect(from, handle, by.x, by.y, shift || kind.type === "stamp");
  return kind.type === "ink" || kind.type === "polygon" || kind.type === "polyLine"
    ? { kind: stretched(kind, from, to) }
    : { rect: to };
}

/** The changes from dragging one end of a line. */
export function redirected(
  annotation: Annotation,
  end: "start" | "end",
  { by, shift }: DragState,
): AnnotationChanges {
  const { kind } = annotation;
  if (kind.type !== "line") return {};
  const moved = { x: kind[end].x + by.x, y: kind[end].y + by.y };
  const other = kind[end === "start" ? "end" : "start"];
  return { kind: { ...kind, [end]: shift ? snapped(other, moved) : moved } };
}
