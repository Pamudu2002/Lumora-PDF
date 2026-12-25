import type { Rect } from "@/lib/ipc";

/** Space between an annotation and the frame around it, in CSS px. */
const GAP_PX = 4;

/** The line around the selected annotation. */
export function FrameOutline({ rect, scale }: { rect: Rect; scale: number }) {
  return (
    <rect
      x={rect.x * scale - GAP_PX}
      y={rect.y * scale - GAP_PX}
      width={rect.width * scale + GAP_PX * 2}
      height={rect.height * scale + GAP_PX * 2}
      className="pointer-events-none fill-none stroke-brand"
      strokeWidth={1.5}
    />
  );
}
