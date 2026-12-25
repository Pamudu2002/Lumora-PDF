import { cn } from "@/lib/cn";
import type { Annotation, AnnotationChanges, Point } from "@/lib/ipc";
import { MARK_COLOR_VALUES } from "@/lib/markColors";
import { useAnnotateStore } from "@/stores/annotate";
import { AnnotationPreview } from "./AnnotationPreview";
import type { PageFrame } from "./pagePoint";
import { usePointerDrag, type DragState } from "./usePointerDrag";

const HANDLE_PX = 9;

export interface HandleKnobProps {
  docId: number;
  annotation: Annotation;
  frame: PageFrame;
  at: Point;
  cursor: string;
  changes: (drag: DragState) => AnnotationChanges;
}

/** One handle; while it's dragged, the annotation is shown as it will be. */
export function HandleKnob({ docId, annotation, frame, at, cursor, changes }: HandleKnobProps) {
  const { id, page, color, opacity } = annotation;
  const { drag, handlers } = usePointerDrag(frame, "resize", (final) => {
    void useAnnotateStore.getState().update({ docId, page, id }, changes(final));
  });
  const next = drag ? changes(drag) : null;
  const center = { x: at.x + (drag?.by.x ?? 0), y: at.y + (drag?.by.y ?? 0) };
  return (
    <>
      {next ? (
        <g className="pointer-events-none">
          <AnnotationPreview
            kind={next.kind ?? annotation.kind}
            rect={next.rect ?? annotation.rect}
            color={color ?? MARK_COLOR_VALUES.penBlack}
            opacity={opacity * 0.7}
            scale={frame.scale}
          />
        </g>
      ) : null}
      <rect
        data-annotation-ui
        x={center.x * frame.scale - HANDLE_PX / 2}
        y={center.y * frame.scale - HANDLE_PX / 2}
        width={HANDLE_PX}
        height={HANDLE_PX}
        rx={2}
        strokeWidth={1.5}
        className={cn("pointer-events-auto fill-surface stroke-brand", drag && "fill-brand")}
        style={{ cursor }}
        {...handlers}
      />
    </>
  );
}
