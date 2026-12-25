import { useState, type PointerEvent } from "react";
import type { Point } from "@/lib/ipc";
import { useAnnotateStore } from "@/stores/annotate";
import { AnnotationPreview } from "./AnnotationPreview";
import { draggedShape, noteRect, placedStamp, type DragTool } from "./drawing";
import { DrawSurface } from "./DrawSurface";
import { FrameRect } from "./FrameRect";
import { boxBetween } from "./geometry";
import type { SurfaceProps } from "./InkSurface";
import { onPage, pagePoint } from "./pagePoint";
import { addAndSelect, placeAt, startText } from "./placeTool";
import { DRAG_START_PX } from "./usePointerDrag";

export interface DragSurfaceProps extends SurfaceProps {
  tool: DragTool | "note" | "freeText" | "stamp";
}

/** Shapes and text boxes drawn with a drag, and everything that is placed with a click. */
export function DragSurface({ docId, page, frame, tool }: DragSurfaceProps) {
  const style = useAnnotateStore((s) => s.styles[tool]);
  const stamp = useAnnotateStore((s) => s.stamp);
  const [from, setFrom] = useState<Point | null>(null);
  const [to, setTo] = useState<Point | null>(null);
  const [regular, setRegular] = useState(false);
  const { size, scale } = frame;
  const at = (e: PointerEvent) => onPage(pagePoint(e.currentTarget, e, frame), frame);
  const isClick = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.y - b.y) * scale < DRAG_START_PX;

  const finish = (start: Point, end: Point, shift: boolean) => {
    if (tool === "note" || tool === "stamp" || isClick(start, end)) {
      placeAt(docId, page, tool, end, size);
    } else if (tool === "freeText") {
      startText(docId, page, start, end, size);
    } else {
      void addAndSelect(docId, page, draggedShape(tool, style, start, end, shift));
    }
  };

  const preview = () => {
    if (!to) return null;
    if (tool === "stamp") {
      const { rect } = placedStamp(stamp, style, to, size).addition;
      return rect ? <FrameRect rect={rect} scale={scale} /> : null;
    }
    if (tool === "note") return <FrameRect rect={noteRect(to, size)} scale={scale} />;
    if (!from || isClick(from, to)) return null;
    if (tool === "freeText") return <FrameRect rect={boxBetween(from, to)} scale={scale} />;
    const { kind, rect } = draggedShape(tool, style, from, to, regular);
    const { color, opacity } = style;
    return <AnnotationPreview {...{ kind, color, opacity, scale }} rect={rect ?? null} />;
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
        setRegular(e.shiftKey);
      }}
      onPointerUp={(e) => {
        if (!from) return;
        setFrom(null);
        finish(from, at(e), e.shiftKey);
      }}
      onPointerLeave={() => {
        if (!from) setTo(null);
      }}
      onPointerCancel={() => {
        setFrom(null);
        setTo(null);
      }}
    >
      {preview()}
    </DrawSurface>
  );
}
