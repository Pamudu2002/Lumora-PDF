import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { OpenDocument } from "@/lib/ipc";
import { useDevicePixelRatio } from "@/lib/useDevicePixelRatio";
import { useAnnotateStore } from "@/stores/annotate";
import { useOrganizeStore, useSelectedPages } from "@/stores/organize";
import { DEFAULT_VIEW, useViewerStore } from "@/stores/viewer";
import { CELL_WIDTHS, cellBox, dropLine, layoutGrid, pagesBetween } from "./gridLayout";
import { PageCell } from "./PageCell";
import { useGridKeys } from "./useGridKeys";
import { useGridPointer } from "./useGridPointer";

export interface PageGridProps {
  doc: OpenDocument;
}

/** Every page of the document as a thumbnail, to select and reorder them. */
export function PageGrid({ doc }: PageGridProps) {
  const { t } = useTranslation();
  const scroller = useRef<HTMLDivElement>(null);
  const [view, setView] = useState({ top: 0, width: 0, height: 0 });
  const dpr = useDevicePixelRatio();
  const step = useOrganizeStore((s) => s.thumbnailStep);
  const selected = useSelectedPages(doc.id);
  const [picked, setActive] = useState(
    () => (useViewerStore.getState().views[doc.id] ?? DEFAULT_VIEW).currentPage,
  );
  const count = doc.pageSizes.length;
  const active = Math.min(picked, Math.max(0, count - 1));
  const grid = useMemo(
    () => layoutGrid(count, view.width, CELL_WIDTHS[step] ?? CELL_WIDTHS[2]),
    [count, view.width, step],
  );

  useEffect(() => {
    const el = scroller.current;
    if (!el) return undefined;
    let frame = 0;
    const read = () => {
      frame = 0;
      setView({ top: el.scrollTop, width: el.clientWidth, height: el.clientHeight });
    };
    const schedule = () => {
      if (!frame) frame = requestAnimationFrame(read);
    };
    const observer = new ResizeObserver(schedule);
    read();
    el.addEventListener("scroll", schedule, { passive: true });
    observer.observe(el);
    return () => {
      el.removeEventListener("scroll", schedule);
      observer.disconnect();
      cancelAnimationFrame(frame);
    };
  }, []);

  // Keep the page that keys act on in view.
  const measured = view.width > 0;
  useEffect(() => {
    const el = scroller.current;
    if (!el || !measured) return;
    const cell = cellBox(grid, active);
    const [top, bottom] = [cell.top - 28, cell.top + grid.pitchY];
    if (top < el.scrollTop) el.scrollTop = top;
    else if (bottom > el.scrollTop + el.clientHeight) el.scrollTop = bottom - el.clientHeight;
  }, [active, grid, measured]);

  const openPage = useCallback(
    (page: number) => {
      useAnnotateStore.getState().setGroup("view");
      useViewerStore.getState().goToPage(doc.id, page);
    },
    [doc.id],
  );
  const { drag, handlers, cancel } = useGridPointer(doc.id, grid, scroller, setActive);
  const cancelDrag = useCallback(() => {
    if (!drag) return false;
    cancel();
    return true;
  }, [drag, cancel]);
  useGridKeys(doc, {
    columns: grid.columns,
    active,
    onActivate: setActive,
    onOpen: openPage,
    cancelDrag,
  });

  const chosen = useMemo(() => new Set(selected), [selected]);
  const pages = measured
    ? pagesBetween(grid, view.top - view.height, view.top + view.height * 2)
    : [];
  const idOf = (page: number) => `page-${doc.id}-${page}`;

  return (
    <div
      ref={scroller}
      role="listbox"
      aria-multiselectable
      aria-label={t("organize.grid")}
      aria-activedescendant={pages.includes(active) ? idOf(active) : undefined}
      data-page-grid
      tabIndex={0}
      className="group/grid absolute inset-0 touch-none overflow-x-hidden overflow-y-auto bg-canvas outline-none select-none"
      {...handlers}
      onDoubleClick={(e) => {
        const cell = (e.target as Element).closest<HTMLElement>("[data-page-cell]");
        if (cell) openPage(Number(cell.dataset.pageCell));
      }}
    >
      <div className="relative" style={{ height: grid.height }}>
        {pages.map((page) => {
          const size = doc.pageSizes[page];
          return size ? (
            <PageCell
              key={page}
              id={idOf(page)}
              docId={doc.id}
              revision={doc.revision}
              page={page}
              size={size}
              grid={grid}
              dpr={dpr}
              selected={chosen.has(page)}
              active={page === active}
              lifted={drag?.type === "move" && chosen.has(page)}
            />
          ) : null;
        })}
        {drag?.type === "move" ? (
          <>
            <span
              aria-hidden
              data-drop-line={drag.before}
              className="pointer-events-none absolute rounded-xs bg-brand"
              style={dropLine(grid, drag.before, drag.at.y)}
            />
            <span
              aria-hidden
              className="pointer-events-none absolute rounded-pill bg-brand px-2.5 py-1 text-label font-semibold text-on-brand shadow-popover"
              style={{ left: drag.at.x + 14, top: drag.at.y + 14 }}
            >
              {t("organize.dragging", { count: selected.length })}
            </span>
          </>
        ) : null}
        {drag?.type === "select" ? (
          <span
            aria-hidden
            className="pointer-events-none absolute border border-brand bg-brand/10"
            style={drag.box}
          />
        ) : null}
      </div>
    </div>
  );
}
