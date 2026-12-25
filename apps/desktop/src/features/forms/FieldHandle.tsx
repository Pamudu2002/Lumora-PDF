import { useEffect } from "react";
import { HANDLES, resizeRect, type Handle } from "@/features/annotate/geometry";
import type { PageFrame } from "@/features/annotate/pagePoint";
import { usePointerDrag, type DragState } from "@/features/annotate/usePointerDrag";
import type { Rect } from "@/lib/ipc";
import { useFormsStore } from "@/stores/forms";
import type { FieldHandlesProps } from "./FieldHandles";

const HANDLE_PX = 9;
const CURSORS = ["nwse", "ns", "nesw", "ew", "nwse", "ns", "nesw", "ew"] as const;

export interface FieldHandleProps extends FieldHandlesProps {
  handle: Handle;
}

/** The box as far as it is on the page. */
function onPage(r: Rect, { size }: PageFrame): Rect {
  const [x, y] = [Math.max(0, r.x), Math.max(0, r.y)];
  return {
    x,
    y,
    width: Math.min(size.width, r.x + r.width) - x,
    height: Math.min(size.height, r.y + r.height) - y,
  };
}

/** One handle; Shift keeps the proportions. */
export function FieldHandle({ docId, widget, frame, handle, onResizing }: FieldHandleProps) {
  const { rect, id } = widget;
  const { scale, rotation } = frame;
  const resized = ({ by, shift }: DragState) =>
    onPage(resizeRect(rect, handle, by.x, by.y, shift), frame);
  const { drag, handlers } = usePointerDrag(frame, "resize", (final) => {
    void useFormsStore.getState().place(docId, [{ id, rect: resized(final) }]);
  });
  const next = drag ? resized(drag) : null;
  useEffect(() => {
    onResizing(next);
    // The box is a new object each time; its numbers say whether it changed.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [next?.x, next?.y, next?.width, next?.height, onResizing]);

  const box = next ?? rect;
  const x = handle.includes("w") ? 0 : handle.includes("e") ? 1 : 0.5;
  const y = handle.includes("n") ? 0 : handle.includes("s") ? 1 : 0.5;
  return (
    <rect
      data-field-handle={handle}
      x={(box.x + box.width * x) * scale - HANDLE_PX / 2}
      y={(box.y + box.height * y) * scale - HANDLE_PX / 2}
      width={HANDLE_PX}
      height={HANDLE_PX}
      rx={2}
      strokeWidth={1.5}
      className="fill-surface stroke-brand"
      style={{
        cursor: `${CURSORS[(HANDLES.indexOf(handle) + rotation / 45) % 8] ?? "ew"}-resize`,
      }}
      {...handlers}
    />
  );
}
