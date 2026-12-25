import type { Rect } from "@/lib/ipc";

/** A dashed box, for annotations whose content isn't drawn while they move. */
export function FrameRect({ rect, scale }: { rect: Rect; scale: number }) {
  return (
    <rect
      x={rect.x * scale}
      y={rect.y * scale}
      width={rect.width * scale}
      height={rect.height * scale}
      strokeDasharray="4 3"
      className="fill-none stroke-brand"
    />
  );
}
