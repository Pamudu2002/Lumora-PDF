// Positions of page thumbnails in the page grid. Every page gets a cell of the same size, so any
// position can be turned into a page without looking at the ones before it.
import type { PagePoints } from "@/lib/tiles";

/** Widths of a cell for the steps of the thumbnail size slider, in CSS px. */
export const CELL_WIDTHS = [96, 120, 146, 184, 232] as const;
/** Room for a portrait page of common paper. */
const CELL_RATIO = 1.3;
export const LABEL_H = 24;
const GAP_X = 24;
const GAP_Y = 28;
const PADDING_X = 40;
const PADDING_Y = 28;
/** Space at the end, so the bar with actions doesn't cover the last row. */
const PADDING_END = 88;
const MAX_WIDTH = 1240;
/** Room the outline of a selected page needs next to the cell. */
const OUTLINE = 5;

export interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

export interface GridLayout {
  count: number;
  columns: number;
  cellWidth: number;
  cellHeight: number;
  left: number;
  pitchX: number;
  pitchY: number;
  /** Height of everything. */
  height: number;
}

export function layoutGrid(count: number, width: number, cellWidth: number): GridLayout {
  const room = Math.max(cellWidth, Math.min(MAX_WIDTH, width - 2 * PADDING_X));
  const columns = Math.max(1, Math.floor((room + GAP_X) / (cellWidth + 2 * OUTLINE + GAP_X)));
  const cellHeight = Math.round(cellWidth * CELL_RATIO);
  const pitchX = (room + GAP_X) / columns;
  const pitchY = cellHeight + LABEL_H + GAP_Y;
  return {
    count,
    columns,
    cellWidth,
    cellHeight,
    left: Math.max(0, (width - room) / 2) + (pitchX - GAP_X - cellWidth) / 2,
    pitchX,
    pitchY,
    height: Math.ceil(count / columns) * pitchY - GAP_Y + PADDING_Y + PADDING_END,
  };
}

/** Where a page's cell is, without its number. */
export function cellBox(grid: GridLayout, page: number): Box {
  return {
    left: grid.left + (page % grid.columns) * grid.pitchX,
    top: PADDING_Y + Math.floor(page / grid.columns) * grid.pitchY,
    width: grid.cellWidth,
    height: grid.cellHeight,
  };
}

/** The size of a page's picture inside its cell. */
export function pictureSize(grid: GridLayout, size: PagePoints): { width: number; height: number } {
  const ratio = size.widthPt > 0 && size.heightPt > 0 ? size.heightPt / size.widthPt : CELL_RATIO;
  const height = Math.min(grid.cellHeight, grid.cellWidth * ratio);
  return {
    width: Math.max(8, Math.round(height / ratio)),
    height: Math.max(8, Math.round(height)),
  };
}

/** Pages with a cell between two heights. */
export function pagesBetween(grid: GridLayout, top: number, bottom: number): number[] {
  const firstRow = Math.max(0, Math.floor((top - PADDING_Y) / grid.pitchY));
  const lastRow = Math.floor((bottom - PADDING_Y) / grid.pitchY);
  const first = firstRow * grid.columns;
  const end = Math.min(grid.count, (lastRow + 1) * grid.columns);
  return Array.from({ length: Math.max(0, end - first) }, (_, i) => first + i);
}

/** Pages whose cell touches a rectangle. */
export function pagesInBox(grid: GridLayout, box: Box): number[] {
  return pagesBetween(grid, box.top, box.top + box.height).filter((page) => {
    const cell = cellBox(grid, page);
    return (
      cell.left < box.left + box.width &&
      cell.left + cell.width > box.left &&
      cell.top < box.top + box.height &&
      cell.top + cell.height > box.top
    );
  });
}

/** The page that dropping at a point puts pages in front of; the page count for the end. */
export function dropPosition(grid: GridLayout, x: number, y: number): number {
  const rows = Math.ceil(grid.count / grid.columns);
  const row = Math.min(rows - 1, Math.max(0, Math.floor((y - PADDING_Y) / grid.pitchY)));
  // How many pages of the row have their middle to the left of the point.
  const column = Math.floor((x - grid.left - grid.cellWidth / 2) / grid.pitchX) + 1;
  const position = row * grid.columns + Math.min(grid.columns, Math.max(0, column));
  return Math.min(grid.count, position);
}

/** The line that shows where dragged pages go. `x` picks the end of a row or the next one's start. */
export function dropLine(grid: GridLayout, before: number, y: number): Box {
  const row = Math.floor((y - PADDING_Y) / grid.pitchY);
  const atRowEnd = before > 0 && (before === grid.count || before % grid.columns === 0);
  const afterPrevious = atRowEnd && row <= Math.floor((before - 1) / grid.columns);
  const cell = cellBox(grid, afterPrevious ? before - 1 : before);
  const middle = (grid.pitchX - grid.cellWidth) / 2;
  const left = afterPrevious ? cell.left + cell.width + middle : cell.left - middle;
  return { left: left - 1.5, top: cell.top, width: 3, height: cell.height };
}
