import type { KeyboardEvent, ReactNode } from "react";
import { useTranslation } from "react-i18next";
import type { Annotation, Point } from "@/lib/ipc";
import { isMovable, useAnnotateStore } from "@/stores/annotate";
import { frameOf, keptOnPage } from "./geometry";
import { HitArea } from "./HitArea";
import { openEditor } from "./openEditor";
import type { PageFrame } from "./pagePoint";
import { useAnnotationName } from "./useAnnotationName";
import { usePointerDrag } from "./usePointerDrag";

export interface AnnotationShapeProps {
  docId: number;
  annotation: Annotation;
  frame: PageFrame;
  selected: boolean;
  /** False while a tool is in use: the pointer then belongs to the tool. */
  interactive: boolean;
  /** Draws the annotation moved by some distance while it is dragged. */
  children: (by: Point | null) => ReactNode;
}

/** The area of an annotation on a page (other than text markup): click, drag and keyboard. */
export function AnnotationShape({
  docId,
  annotation,
  frame,
  selected,
  interactive,
  children,
}: AnnotationShapeProps) {
  const { t } = useTranslation();
  const name = useAnnotationName(annotation.kind);
  const nudged = useAnnotateStore((s) => (selected ? s.nudged : null));
  const { id, page, kind, rect } = annotation;
  const movable = isMovable(annotation);
  const comment = annotation.contents.trim();
  const inBounds = (by: Point) => keptOnPage(by, frameOf(annotation), frame.size);
  const { drag, handlers } = usePointerDrag(
    frame,
    interactive && movable ? "move" : null,
    ({ by }) => {
      void useAnnotateStore.getState().update({ docId, page, id }, { offset: inBounds(by) });
    },
  );

  const choose = () => {
    const { group, setGroup, select } = useAnnotateStore.getState();
    // Notes can be picked while reading, too.
    if (group !== "annotate") setGroup("annotate");
    select({ docId, page, id });
  };
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key !== "Enter" && e.key !== " ") return;
    e.preventDefault();
    e.stopPropagation();
    if (selected) openEditor(docId, annotation);
    else choose();
  };

  return (
    <g
      role="button"
      tabIndex={0}
      data-annotation={id}
      data-annotation-shape
      aria-pressed={selected}
      aria-label={
        comment
          ? t("annotate.markedWithComment", { name, page: page + 1, comment })
          : t("annotate.marked", { name, page: page + 1 })
      }
      className="outline-none focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus"
      style={{ cursor: interactive ? (movable ? "move" : "pointer") : undefined }}
      onKeyDown={onKeyDown}
      onDoubleClick={() => {
        openEditor(docId, annotation);
      }}
      {...handlers}
      onPointerDown={(e) => {
        if (e.button === 0 && interactive) choose();
        handlers.onPointerDown(e);
      }}
      onMouseDown={(e) => {
        // Don't start selecting text; take the focus, so a field being typed in is done.
        e.preventDefault();
        e.currentTarget.focus({ preventScroll: true });
      }}
      onClick={choose}
    >
      {comment ? <title>{comment}</title> : null}
      <HitArea kind={kind} rect={rect} scale={frame.scale} interactive={interactive} />
      {children(drag ? inBounds(drag.by) : nudged)}
    </g>
  );
}
