import { ChevronLeft, ChevronRight } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { IconButton } from "@/components/ui/IconButton";
import { cn } from "@/lib/cn";
import type { OpenDocument } from "@/lib/ipc";
import { thumbnailUrl } from "@/lib/tiles";

/** Paper shape for the preview (US Letter); the page is fitted inside it like the printout. */
const PAPER_RATIO = 8.5 / 11;
/** Preview image resolution (longer edge, device px). */
const PREVIEW_PX = 900;

export interface PrintPreviewProps {
  doc: OpenDocument;
  /** The pages that will print, in order; null while the page range is invalid. */
  pages: number[] | null;
  landscape: boolean;
  color: boolean;
}

/** How the chosen pages will come out: one sheet at a time, fitted to the paper. */
export function PrintPreview({ doc, pages, landscape, color }: PrintPreviewProps) {
  const { t } = useTranslation();
  const [index, setIndex] = useState(0);
  const total = pages?.length ?? 0;
  const at = Math.min(index, Math.max(total - 1, 0));
  const page = pages?.[at];

  return (
    <section
      aria-label={t("print.preview")}
      className="flex min-h-0 flex-col items-center justify-center gap-3 bg-canvas p-6"
    >
      <div
        className="flex max-h-full max-w-full items-center justify-center bg-paper shadow-page"
        style={{
          aspectRatio: landscape ? 1 / PAPER_RATIO : PAPER_RATIO,
          height: landscape ? undefined : "100%",
          width: landscape ? "100%" : undefined,
        }}
      >
        {page === undefined ? (
          <p className="m-0 p-6 text-center text-body text-ink-muted">
            {t("print.nothingSelected")}
          </p>
        ) : (
          <img
            key={page}
            alt={t("print.previewPage", { page: page + 1 })}
            src={thumbnailUrl({ docId: doc.id, page, maxPx: PREVIEW_PX, rev: doc.revision })}
            className={cn("size-full object-contain select-none", !color && "grayscale")}
            draggable={false}
          />
        )}
      </div>
      {total > 1 ? (
        <div className="flex items-center gap-2 text-label text-ink-muted tabular-nums">
          <IconButton
            size="sm"
            label={t("print.previousPage")}
            icon={<ChevronLeft size={16} strokeWidth={1.75} />}
            disabled={at === 0}
            onClick={() => {
              setIndex(at - 1);
            }}
          />
          <span aria-live="polite">{t("print.previewPosition", { current: at + 1, total })}</span>
          <IconButton
            size="sm"
            label={t("print.nextPage")}
            icon={<ChevronRight size={16} strokeWidth={1.75} />}
            disabled={at >= total - 1}
            onClick={() => {
              setIndex(at + 1);
            }}
          />
        </div>
      ) : null}
    </section>
  );
}
