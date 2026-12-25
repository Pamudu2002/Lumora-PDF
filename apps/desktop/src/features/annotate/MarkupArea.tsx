import { useTranslation } from "react-i18next";
import { cn } from "@/lib/cn";
import type { Annotation, Rect } from "@/lib/ipc";
import { useAnnotateStore } from "@/stores/annotate";
import { openEditor } from "./openEditor";
import { useAnnotationName } from "./useAnnotationName";

export interface MarkupAreaProps {
  docId: number;
  annotation: Annotation;
  rects: Rect[];
  scale: number;
  selected: boolean;
}

/**
 * The areas of a highlight or line on text, as one button. They ignore the pointer so the text
 * under them can still be selected; `useMarkupPointer` finds the one that was clicked.
 */
export function MarkupArea({ docId, annotation, rects, scale, selected }: MarkupAreaProps) {
  const { t } = useTranslation();
  const name = useAnnotationName(annotation.kind);
  const { id, page } = annotation;
  const comment = annotation.contents.trim();
  const left = Math.min(...rects.map((r) => r.x));
  const top = Math.min(...rects.map((r) => r.y));
  return (
    <button
      type="button"
      data-annotation={id}
      data-annotation-page={page}
      aria-pressed={selected}
      aria-label={
        comment
          ? t("annotate.markedWithComment", { name, page: page + 1, comment })
          : t("annotate.marked", { name, page: page + 1 })
      }
      className="group absolute size-0 border-0 bg-transparent p-0 outline-none"
      style={{ left: left * scale, top: top * scale }}
      onClick={() => {
        if (selected) openEditor(docId, annotation);
        else useAnnotateStore.getState().select({ docId, page, id });
      }}
    >
      {rects.map((r, i) => (
        <span
          key={i}
          data-annotation-area
          className={cn(
            "absolute rounded-[2px] group-focus-visible:outline-2 group-focus-visible:outline-offset-1 group-focus-visible:outline-focus",
            selected && "outline-2 outline-offset-1 outline-brand",
          )}
          style={{
            left: (r.x - left) * scale,
            top: (r.y - top) * scale,
            width: r.width * scale,
            height: r.height * scale,
          }}
        />
      ))}
    </button>
  );
}
