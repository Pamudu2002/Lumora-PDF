import { useState, type PointerEvent } from "react";
import type { Annotation, Point } from "@/lib/ipc";
import { useAnnotateStore } from "@/stores/annotate";
import { DrawSurface } from "./DrawSurface";
import { smoothPath, strokeHit } from "./geometry";
import type { SurfaceProps } from "./InkSurface";
import { pagePoint } from "./pagePoint";

/** How close the pointer must come to a stroke, in CSS px. */
const REACH_PX = 7;

export interface EraserSurfaceProps extends SurfaceProps {
  items: Annotation[];
}

/** Which strokes of which drawings are erased. */
type Erased = Map<string, Set<number>>;

function withErased(
  before: Erased,
  items: Annotation[],
  a: Point,
  b: Point,
  reach: number,
): Erased {
  let next = before;
  for (const { id, kind, editable } of items) {
    if (kind.type !== "ink" || !editable) continue;
    kind.strokes.forEach((stroke, i) => {
      if (next.get(id)?.has(i) || !strokeHit(stroke, a, b, reach + kind.width / 2)) return;
      next = new Map(next).set(id, new Set([...(next.get(id) ?? []), i]));
    });
  }
  return next;
}

/** Removes the pen strokes that are dragged over, all as one step. */
export function EraserSurface({ docId, page, frame, items }: EraserSurfaceProps) {
  const [last, setLast] = useState<Point | null>(null);
  const [erased, setErased] = useState<Erased>(new Map());
  const { scale } = frame;
  const wipe = (e: PointerEvent, from: Point | null) => {
    const to = pagePoint(e.currentTarget, e, frame);
    setLast(to);
    setErased(withErased(erased, items, from ?? to, to, REACH_PX / scale));
  };

  return (
    <DrawSurface
      frame={frame}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        wipe(e, null);
      }}
      onPointerMove={(e) => {
        if (last) wipe(e, last);
      }}
      onPointerUp={() => {
        setLast(null);
        setErased(new Map());
        void useAnnotateStore.getState().erase(docId, page, erased);
      }}
      onPointerCancel={() => {
        setLast(null);
        setErased(new Map());
      }}
    >
      {items.map(({ id, kind }) =>
        kind.type === "ink"
          ? kind.strokes.map((stroke, i) =>
              erased.get(id)?.has(i) ? (
                <path
                  key={`${id}-${i}`}
                  d={smoothPath(stroke, scale)}
                  strokeWidth={(kind.width + 1) * scale}
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  className="fill-none stroke-paper opacity-80"
                />
              ) : null,
            )
          : null,
      )}
      {last ? (
        <circle
          cx={last.x * scale}
          cy={last.y * scale}
          r={REACH_PX}
          className="fill-none stroke-ink-muted"
        />
      ) : null}
    </DrawSurface>
  );
}
