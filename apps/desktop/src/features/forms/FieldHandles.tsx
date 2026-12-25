import { HANDLES } from "@/features/annotate/geometry";
import type { PageFrame } from "@/features/annotate/pagePoint";
import type { FieldWidget, Rect } from "@/lib/ipc";
import { FieldHandle } from "./FieldHandle";

/** Below this many CSS px, a side has no handle of its own next to the ones at its corners. */
const SIDE_ROOM = 28;

export interface FieldHandlesProps {
  docId: number;
  widget: FieldWidget;
  frame: PageFrame;
  onResizing: (rect: Rect | null) => void;
}

/** The handles around the picked field, to resize it. */
export function FieldHandles({ docId, widget, frame, onResizing }: FieldHandlesProps) {
  const { rect } = widget;
  const handles = HANDLES.filter((handle) => {
    if (handle.length === 2) return true;
    const side = handle === "n" || handle === "s" ? rect.width : rect.height;
    return side * frame.scale >= SIDE_ROOM;
  });
  return handles.map((handle) => (
    <FieldHandle
      key={handle}
      docId={docId}
      widget={widget}
      frame={frame}
      handle={handle}
      onResizing={onResizing}
    />
  ));
}
