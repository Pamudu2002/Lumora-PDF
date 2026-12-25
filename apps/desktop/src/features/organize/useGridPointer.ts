import { useCallback, useEffect, useRef, useState, type PointerEvent, type RefObject } from "react";
import { useOrganizeStore } from "@/stores/organize";
import { dropPosition, pagesInBox, type Box, type GridLayout } from "./gridLayout";
import { NO_SELECTION, clickPage, selectPages, staysPut } from "./selection";

/** Pointer travel in CSS px before a press counts as a drag. */
const DRAG_START_PX = 5;
/** Distance from the top and bottom edge where dragging scrolls, and how fast at most. */
const EDGE_PX = 56;
const MAX_SCROLL_PX = 18;

interface Spot {
  x: number;
  y: number;
}

/** What a drag in the grid is doing. */
export type GridDrag =
  | { type: "move"; before: number; at: Spot }
  /** Selecting with a rectangle. */
  | { type: "select"; box: Box };

interface Press {
  start: Spot;
  /** The page that was pressed, or null for the space between pages. */
  page: number | null;
  shift: boolean;
  ctrl: boolean;
  /** What stays selected while selecting with a rectangle. */
  kept: readonly number[];
  /** Where the pointer is in the window, for scrolling while it doesn't move. */
  client: { clientX: number; clientY: number };
  dragging: boolean;
}

function boxBetween(a: Spot, b: Spot): Box {
  return {
    left: Math.min(a.x, b.x),
    top: Math.min(a.y, b.y),
    width: Math.abs(a.x - b.x),
    height: Math.abs(a.y - b.y),
  };
}

/**
 * The mouse in the page grid: a click selects, dragging a page moves the selected ones, and
 * dragging from the space between pages selects with a rectangle. Dragging near the top or bottom
 * edge scrolls.
 */
export function useGridPointer(
  docId: number,
  grid: GridLayout,
  scroller: RefObject<HTMLElement | null>,
  onActivate: (page: number) => void,
) {
  const press = useRef<Press | null>(null);
  const [drag, setDrag] = useState<GridDrag | null>(null);
  const select = useOrganizeStore((s) => s.select);
  const edit = useOrganizeStore((s) => s.edit);
  const selection = () => useOrganizeStore.getState().selections[docId] ?? NO_SELECTION;

  const spotOf = useCallback(
    ({ clientX, clientY }: { clientX: number; clientY: number }): Spot => {
      const el = scroller.current;
      const rect = el?.getBoundingClientRect();
      return {
        x: clientX - (rect?.left ?? 0) + (el?.scrollLeft ?? 0),
        y: clientY - (rect?.top ?? 0) + (el?.scrollTop ?? 0),
      };
    },
    [scroller],
  );

  /** Updates the drag for where the pointer is now. */
  const follow = useCallback(() => {
    const current = press.current;
    if (!current?.dragging) return;
    const at = spotOf(current.client);
    if (current.page !== null) {
      setDrag({ type: "move", before: dropPosition(grid, at.x, at.y), at });
      return;
    }
    const box = boxBetween(current.start, at);
    setDrag({ type: "select", box });
    select(docId, selectPages([...current.kept, ...pagesInBox(grid, box)]));
  }, [docId, grid, select, spotOf]);

  const dragging = drag !== null;
  useEffect(() => {
    if (!dragging) return undefined;
    let frame = 0;
    const step = () => {
      frame = requestAnimationFrame(step);
      const el = scroller.current;
      const y = press.current?.client.clientY;
      if (!el || y === undefined) return;
      const rect = el.getBoundingClientRect();
      const above = rect.top + EDGE_PX - y;
      const below = y - (rect.bottom - EDGE_PX);
      const by = (Math.min(EDGE_PX, Math.max(above, below, 0)) / EDGE_PX) * MAX_SCROLL_PX;
      if (by === 0) return;
      const before = el.scrollTop;
      el.scrollTop += above > below ? -by : by;
      if (el.scrollTop !== before) follow();
    };
    frame = requestAnimationFrame(step);
    return () => {
      cancelAnimationFrame(frame);
    };
  }, [dragging, follow, scroller]);

  const stop = () => {
    press.current = null;
    setDrag(null);
  };

  const handlers = {
    onPointerDown: (e: PointerEvent<HTMLElement>) => {
      const el = scroller.current;
      // Presses on the scroll bar arrive here too.
      if (e.button !== 0 || (el && e.clientX > el.getBoundingClientRect().left + el.clientWidth)) {
        return;
      }
      const cell = (e.target as Element).closest<HTMLElement>("[data-page-cell]");
      const page = cell ? Number(cell.dataset.pageCell) : null;
      const ctrl = e.ctrlKey || e.metaKey;
      press.current = {
        start: spotOf(e),
        page,
        shift: e.shiftKey,
        ctrl,
        kept: ctrl || e.shiftKey ? selection().pages : [],
        client: { clientX: e.clientX, clientY: e.clientY },
        dragging: false,
      };
    },
    onPointerMove: (e: PointerEvent<HTMLElement>) => {
      const current = press.current;
      if (!current) return;
      current.client = { clientX: e.clientX, clientY: e.clientY };
      if (!current.dragging) {
        const at = spotOf(e);
        if (Math.hypot(at.x - current.start.x, at.y - current.start.y) < DRAG_START_PX) return;
        current.dragging = true;
        // Not before the drag starts: it would send clicks to the grid instead of the page.
        e.currentTarget.setPointerCapture(e.pointerId);
        const { page } = current;
        if (page !== null && !selection().pages.includes(page)) {
          select(docId, clickPage(selection(), page, { shift: false, ctrl: current.ctrl }));
          onActivate(page);
        }
      }
      follow();
    },
    onPointerUp: (e: PointerEvent<HTMLElement>) => {
      const current = press.current;
      stop();
      if (!current) return;
      const { page, shift, ctrl } = current;
      if (!current.dragging) {
        if (page !== null) {
          select(docId, clickPage(selection(), page, { shift, ctrl }));
          onActivate(page);
        } else if (!shift && !ctrl) select(docId, NO_SELECTION);
        return;
      }
      if (page === null) return;
      const at = spotOf(e);
      const before = dropPosition(grid, at.x, at.y);
      const pages = [...selection().pages];
      if (!staysPut(pages, before)) void edit(docId, { type: "move", pages, before });
    },
    onPointerCancel: stop,
  };

  return { drag, handlers, cancel: stop };
}
