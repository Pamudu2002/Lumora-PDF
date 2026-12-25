import type { Annotation, Point } from "@/lib/ipc";
import { MARK_COLOR_VALUES } from "@/lib/markColors";
import { AnnotationPreview } from "./AnnotationPreview";
import { movedKind, movedRect } from "./geometry";

export interface MovedPreviewProps {
  annotation: Annotation;
  by: Point;
  scale: number;
}

/** An annotation where it is being moved to. */
export function MovedPreview({ annotation, by, scale }: MovedPreviewProps) {
  const { kind, rect, color, opacity } = annotation;
  return (
    <AnnotationPreview
      kind={movedKind(kind, by)}
      rect={movedRect(rect, by)}
      color={color ?? MARK_COLOR_VALUES.penBlack}
      opacity={opacity * 0.7}
      scale={scale}
    />
  );
}
