import { useState, type PointerEvent } from "react";
import { DrawSurface } from "@/features/annotate/DrawSurface";
import { FrameRect } from "@/features/annotate/FrameRect";
import { boxBetween } from "@/features/annotate/geometry";
import { onPage, pagePoint, type PageFrame } from "@/features/annotate/pagePoint";
import { DRAG_START_PX } from "@/features/annotate/usePointerDrag";
import type { FieldTool } from "@/lib/formFields";
import type { Point, Rect } from "@/lib/ipc";
import { addField, boxAt } from "./newField";

/** Smallest side of a field that is drawn, in points. */
const MIN_SIDE = 6;

export interface FieldDrawSurfaceProps {
  docId: number;
  page: number;
  frame: PageFrame;
  tool: FieldTool;
}

/** Takes the pointer while a field tool is in use: drag to draw a field, click to place one. */
export function FieldDrawSurface({ docId, page, frame, tool }: FieldDrawSurfaceProps) {
  const [from, setFrom] = useState<Point | null>(null);
  const [to, setTo] = useState<Point | null>(null);
  const at = (e: PointerEvent) => onPage(pagePoint(e.currentTarget, e, frame), frame);
  /** The field for a drag, or for a click where the pointer is. */
  const boxOf = (start: Point | null, end: Point): Rect => {
    const drawn = start ? boxBetween(start, end) : null;
    const isClick =
      !drawn || Math.hypot(drawn.width, drawn.height) * frame.scale < DRAG_START_PX * 2;
    if (isClick) return boxAt(tool, end, frame.size);
    return {
      ...drawn,
      width: Math.max(MIN_SIDE, drawn.width),
      height: Math.max(MIN_SIDE, drawn.height),
    };
  };

  return (
    <DrawSurface
      frame={frame}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        setFrom(at(e));
        setTo(at(e));
      }}
      onPointerMove={(e) => {
        setTo(at(e));
      }}
      onPointerUp={(e) => {
        if (!from) return;
        setFrom(null);
        void addField(docId, page, tool, boxOf(from, at(e)));
      }}
      onPointerLeave={() => {
        if (!from) setTo(null);
      }}
      onPointerCancel={() => {
        setFrom(null);
        setTo(null);
      }}
    >
      {to ? <FrameRect rect={boxOf(from, to)} scale={frame.scale} /> : null}
    </DrawSurface>
  );
}
