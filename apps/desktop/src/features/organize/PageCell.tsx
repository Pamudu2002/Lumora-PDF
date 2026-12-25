import { Check } from "lucide-react";
import { memo } from "react";
import { useTranslation } from "react-i18next";
import { cn } from "@/lib/cn";
import type { PageSize } from "@/lib/ipc";
import { thumbnailUrl } from "@/lib/tiles";
import { cellBox, pictureSize, type GridLayout } from "./gridLayout";

export interface PageCellProps {
  id: string;
  docId: number;
  revision: number;
  page: number;
  size: PageSize;
  grid: GridLayout;
  dpr: number;
  selected: boolean;
  /** The page that keys act on. */
  active: boolean;
  /** Being dragged to another place. */
  lifted: boolean;
}

/** One page in the page grid. */
export const PageCell = memo(function PageCell({
  id,
  docId,
  revision,
  page,
  size,
  grid,
  dpr,
  selected,
  active,
  lifted,
}: PageCellProps) {
  const { t } = useTranslation();
  const box = cellBox(grid, page);
  const picture = pictureSize(grid, size);
  // Rounded up so that nearby sizes share a rendering.
  const maxPx = Math.ceil((Math.max(picture.width, picture.height) * dpr) / 32) * 32;
  return (
    <div
      id={id}
      role="option"
      aria-selected={selected}
      aria-label={t("viewer.pageLabel", { page: page + 1 })}
      aria-setsize={grid.count}
      aria-posinset={page + 1}
      data-page-cell={page}
      className={cn(
        "group absolute flex cursor-pointer flex-col items-center gap-2",
        lifted && "opacity-45",
      )}
      style={{ left: box.left, top: box.top, width: box.width }}
    >
      <span className="grid w-full place-items-center" style={{ height: box.height }}>
        <span
          className={cn(
            "relative block bg-paper shadow-page",
            selected
              ? "outline-2 outline-offset-3 outline-brand"
              : "group-hover:outline-1 group-hover:outline-offset-3 group-hover:outline-line-strong",
            active &&
              "group-focus-visible/grid:ring-2 group-focus-visible/grid:ring-focus group-focus-visible/grid:ring-offset-6 group-focus-visible/grid:ring-offset-canvas",
          )}
          style={picture}
        >
          <img
            src={thumbnailUrl({ docId, page, maxPx: Math.min(2048, maxPx), rev: revision })}
            alt=""
            draggable={false}
            decoding="async"
            className="block size-full select-none"
          />
          {selected ? (
            <span className="absolute top-1.5 right-1.5 grid size-5 place-items-center rounded-pill bg-brand text-on-brand">
              <Check size={12} strokeWidth={2.5} aria-hidden />
            </span>
          ) : null}
        </span>
      </span>
      <span
        className={cn(
          "rounded-sm px-1.5 text-caption tabular-nums",
          selected ? "bg-selected font-semibold text-brand" : "text-ink-muted",
        )}
      >
        {page + 1}
      </span>
    </div>
  );
});
