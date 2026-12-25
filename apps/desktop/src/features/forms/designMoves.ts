import { boundsOf } from "@/features/annotate/geometry";
import type { FieldWidget, Point, Rect } from "@/lib/ipc";
import { selectedPlaces, useFormsStore } from "@/stores/forms";

/** The places that are picked in the designer. */
export function pickedPlaces(docId: number): FieldWidget[] {
  const state = useFormsStore.getState();
  const picked = selectedPlaces(state, docId);
  return (state.forms[docId]?.fields ?? [])
    .flatMap((f) => f.widgets)
    .filter((w) => picked.includes(w.id));
}

/** Where the picked places go when they move. */
export function movedPlaces(docId: number, by: Point): { id: string; rect: Rect }[] {
  return pickedPlaces(docId).map(({ id, rect }) => ({
    id,
    rect: { ...rect, x: rect.x + by.x, y: rect.y + by.y },
  }));
}

/** The box around the picked places of a page. */
export function boundsOfPlaces(docId: number, page: number): Rect | null {
  const rects = pickedPlaces(docId)
    .filter((w) => w.page === page)
    .map((w) => w.rect);
  if (rects.length === 0) return null;
  return boundsOf(
    rects.flatMap((r) => [
      { x: r.x, y: r.y },
      { x: r.x + r.width, y: r.y + r.height },
    ]),
  );
}
