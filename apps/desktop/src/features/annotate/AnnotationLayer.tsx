import { memo, useEffect, useMemo } from "react";
import type { Rotation } from "@/features/viewer/layout";
import { getAnnotations, type Annotation } from "@/lib/ipc";
import type { PagePoints } from "@/lib/tiles";
import { pageKey, useAnnotateStore } from "@/stores/annotate";
import { AnnotationPreview } from "./AnnotationPreview";
import { AnnotationShape } from "./AnnotationShape";
import { DrawLayer } from "./DrawLayer";
import { MarkupArea } from "./MarkupArea";
import { MovedPreview } from "./MovedPreview";
import type { PageFrame } from "./pagePoint";
import { SelectionFrame } from "./SelectionFrame";
import { TextBoxEditor } from "./TextBoxEditor";

const NONE: Annotation[] = [];

export interface AnnotationLayerProps {
  docId: number;
  page: number;
  size: PagePoints;
  rotation: Rotation;
  revision: number;
  /** CSS px per display point. */
  scale: number;
  /** False in the View group, where only notes can be clicked. */
  annotating: boolean;
}

/**
 * What can be done with the annotations of a page: picking, moving and resizing them, drawing new
 * ones and writing in them. The annotations themselves are part of the rendered page.
 */
export const AnnotationLayer = memo(function AnnotationLayer({
  docId,
  page,
  size,
  rotation,
  revision,
  scale,
  annotating,
}: AnnotationLayerProps) {
  const items = useAnnotateStore((s) => s.pages[pageKey(docId, page)]);
  const selectedId = useAnnotateStore((s) =>
    s.selected?.docId === docId && s.selected.page === page ? s.selected.id : null,
  );
  const tool = useAnnotateStore((s) => s.tool);
  const allPending = useAnnotateStore((s) => s.pending);
  const editor = useAnnotateStore((s) =>
    s.editor?.docId === docId && s.editor.page === page ? s.editor : null,
  );
  const moving = useAnnotateStore((s) => s.dragging === "move" || s.nudged !== null);
  const setPage = useAnnotateStore((s) => s.setPage);
  const { widthPt, heightPt } = size;
  const frame = useMemo<PageFrame>(
    () => ({ size: { width: widthPt, height: heightPt }, rotation, scale }),
    [widthPt, heightPt, rotation, scale],
  );

  useEffect(() => {
    let cancelled = false;
    getAnnotations(docId, page)
      .then((loaded) => {
        if (!cancelled) setPage(docId, page, loaded);
      })
      // A page whose annotations can't be read still shows them in its image.
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [docId, page, revision, setPage]);

  const pending = allPending.filter((p) => p.docId === docId && p.page === page);
  const shapes = (items ?? []).filter(
    ({ kind }) => kind.type !== "markup" && (annotating || kind.type === "note"),
  );
  const selected = items?.find((a) => a.id === selectedId) ?? null;
  const framed = selected && selected.kind.type !== "markup" && tool === null && !editor;

  return (
    <div className="pointer-events-none absolute inset-0">
      {annotating
        ? items?.map((item) =>
            item.kind.type === "markup" && item.kind.rects.length > 0 ? (
              <MarkupArea
                key={item.id}
                docId={docId}
                annotation={item}
                rects={item.kind.rects}
                scale={scale}
                selected={item.id === selectedId}
              />
            ) : null,
          )
        : null}
      <svg
        className="pointer-events-none absolute top-0 left-0 overflow-visible"
        width={widthPt * scale}
        height={heightPt * scale}
      >
        {shapes.map((item) => (
          <AnnotationShape
            key={item.id}
            docId={docId}
            annotation={item}
            frame={frame}
            selected={item.id === selectedId}
            interactive={tool === null}
          >
            {(by) => (by ? <MovedPreview annotation={item} by={by} scale={scale} /> : null)}
          </AnnotationShape>
        ))}
        {pending.map(({ key, annotation }) => (
          <AnnotationPreview
            key={key}
            kind={annotation.kind}
            rect={annotation.rect}
            color={annotation.color}
            opacity={annotation.opacity}
            scale={scale}
          />
        ))}
        {editor?.kind === "note" && editor.id === null ? (
          <AnnotationPreview
            kind={{ type: "note", icon: "Comment" }}
            rect={editor.rect}
            color={editor.style.color}
            opacity={editor.style.opacity}
            scale={scale}
          />
        ) : null}
        {framed && !moving ? (
          <SelectionFrame docId={docId} annotation={selected} frame={frame} />
        ) : null}
      </svg>
      {annotating && tool ? (
        <DrawLayer docId={docId} page={page} tool={tool} frame={frame} items={items ?? NONE} />
      ) : null}
      {editor?.kind === "freeText" ? (
        <TextBoxEditor key={editor.id ?? "new"} editor={editor} scale={scale} />
      ) : null}
    </div>
  );
});
