import { useRef, useState, type PointerEvent } from "react";
import type { Point } from "@/lib/ipc";
import { useAnnotateStore } from "@/stores/annotate";
import { pagePoint, type PageFrame } from "./pagePoint";

/** Pointer travel in CSS px before a press counts as a drag. */
export const DRAG_START_PX = 3;

/** How far the pointer has been dragged, in points. */
export interface DragState {
  by: Point;
  shift: boolean;
}

/**
 * Dragging something on a page. Returns how far it has been dragged (null when it isn't) and the
 * handlers for the element; `onDrop` gets the final distance.
 */
export function usePointerDrag(
  frame: PageFrame,
  /** What the drag does, or null when dragging isn't possible. */
  purpose: "move" | "resize" | null,
  onDrop: (drag: DragState) => void,
) {
  const start = useRef<Point | null>(null);
  const [drag, setDrag] = useState<DragState | null>(null);
  const setDragging = useAnnotateStore((s) => s.setDragging);

  const measure = (e: PointerEvent): DragState | null => {
    if (!start.current) return null;
    const p = pagePoint(e.currentTarget, e, frame);
    const by = { x: p.x - start.current.x, y: p.y - start.current.y };
    if (!drag && Math.hypot(by.x, by.y) * frame.scale < DRAG_START_PX) return null;
    return { by, shift: e.shiftKey };
  };
  const stop = () => {
    start.current = null;
    setDrag(null);
    setDragging(null);
  };

  return {
    drag,
    handlers: {
      onPointerDown: (e: PointerEvent) => {
        if (!purpose || e.button !== 0) return;
        e.stopPropagation();
        start.current = pagePoint(e.currentTarget, e, frame);
        e.currentTarget.setPointerCapture(e.pointerId);
      },
      /** Returns how far it is dragged now, for what moves along. */
      onPointerMove: (e: PointerEvent): DragState | null => {
        const next = measure(e);
        if (!next) return null;
        if (!drag) setDragging(purpose);
        setDrag(next);
        return next;
      },
      onPointerUp: (e: PointerEvent) => {
        const final = measure(e);
        stop();
        if (final) onDrop(final);
      },
      onPointerCancel: stop,
    },
  };
}
