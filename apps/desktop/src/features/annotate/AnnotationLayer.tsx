import { memo, useEffect } from "react";
import { useTranslation } from "react-i18next";
import { cn } from "@/lib/cn";
import { getMarkup } from "@/lib/ipc";
import { pageKey, useAnnotateStore } from "@/stores/annotate";

export interface AnnotationLayerProps {
  docId: number;
  page: number;
  revision: number;
  /** CSS px per display point. */
  scale: number;
}

/**
 * The text markup on a page as focusable areas, with an outline around the selected one. The marks
 * themselves are part of the rendered page. The areas ignore the pointer so text under them can
 * still be selected; `useMarkupPointer` finds the one that was clicked.
 */
export const AnnotationLayer = memo(function AnnotationLayer({
  docId,
  page,
  revision,
  scale,
}: AnnotationLayerProps) {
  const { t } = useTranslation();
  const items = useAnnotateStore((s) => s.pages[pageKey(docId, page)]);
  const selectedId = useAnnotateStore((s) =>
    s.selected?.docId === docId && s.selected.page === page ? s.selected.id : null,
  );
  const select = useAnnotateStore((s) => s.select);
  const setPage = useAnnotateStore((s) => s.setPage);

  useEffect(() => {
    let cancelled = false;
    getMarkup(docId, page)
      .then((markup) => {
        if (!cancelled) setPage(docId, page, markup);
      })
      // A page whose annotations can't be read still shows them in its image.
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [docId, page, revision, setPage]);

  if (!items || items.length === 0) return null;
  return (
    <div className="pointer-events-none absolute inset-0">
      {items.map((item) => {
        const left = Math.min(...item.rects.map((r) => r.x));
        const top = Math.min(...item.rects.map((r) => r.y));
        const name = t(`annotate.${item.style}`);
        const comment = item.contents.trim();
        return (
          <button
            key={item.id}
            type="button"
            data-annotation={item.id}
            data-annotation-page={page}
            aria-pressed={item.id === selectedId}
            aria-label={
              comment
                ? t("annotate.markedWithComment", { name, page: page + 1, comment })
                : t("annotate.marked", { name, page: page + 1 })
            }
            className="group absolute size-0 border-0 bg-transparent p-0 outline-none"
            style={{ left: left * scale, top: top * scale }}
            onClick={() => {
              select({ docId, page, id: item.id });
            }}
          >
            {item.rects.map((r, i) => (
              <span
                key={i}
                data-annotation-area
                className={cn(
                  "absolute rounded-[2px] group-focus-visible:outline-2 group-focus-visible:outline-offset-1 group-focus-visible:outline-focus",
                  item.id === selectedId && "outline-2 outline-offset-1 outline-brand",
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
      })}
    </div>
  );
});
