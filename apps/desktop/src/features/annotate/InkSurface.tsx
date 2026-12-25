import { useState, type PointerEvent } from "react";
import type { Point } from "@/lib/ipc";
import { useAnnotateStore } from "@/stores/annotate";
import { AnnotationPreview } from "./AnnotationPreview";
import { DrawSurface } from "./DrawSurface";
import { smoothStroke } from "./geometry";
import { onPage, pagePoint, type PageFrame } from "./pagePoint";

export interface SurfaceProps {
  docId: number;
  page: number;
  frame: PageFrame;
}

/** Freehand drawing. The tool stays in use, so several strokes can follow each other. */
export function InkSurface({ docId, page, frame }: SurfaceProps) {
  const style = useAnnotateStore((s) => s.styles.ink);
  const [points, setPoints] = useState<Point[]>([]);
  const at = (e: PointerEvent, client: { clientX: number; clientY: number }) =>
    onPage(pagePoint(e.currentTarget, client, frame), frame);

  return (
    <DrawSurface
      frame={frame}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        setPoints([at(e, e)]);
      }}
      onPointerMove={(e) => {
        if (points.length === 0) return;
        // The browser joins fast moves into one event; the points in between make a finer line.
        const coalesced = e.nativeEvent.getCoalescedEvents();
        const added = (coalesced.length > 0 ? coalesced : [e]).map((c) => at(e, c));
        setPoints((before) => [...before, ...added]);
      }}
      onPointerUp={() => {
        if (points.length === 0) return;
        setPoints([]);
        void useAnnotateStore.getState().drawStroke(docId, page, smoothStroke(points));
      }}
      onPointerCancel={() => {
        setPoints([]);
      }}
    >
      {points.length > 0 ? (
        <AnnotationPreview
          kind={{ type: "ink", strokes: [points], width: style.width }}
          rect={null}
          color={style.color}
          opacity={style.opacity}
          scale={frame.scale}
        />
      ) : null}
    </DrawSurface>
  );
}
