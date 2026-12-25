import type { ComponentProps } from "react";
import type { PageFrame } from "./pagePoint";

export interface DrawSurfaceProps extends ComponentProps<"svg"> {
  frame: PageFrame;
}

/** An SVG over the whole page that takes the pointer. */
export function DrawSurface({ frame, children, ...props }: DrawSurfaceProps) {
  const { size, scale } = frame;
  return (
    <svg
      aria-hidden
      data-annotation-ui
      data-draw-surface
      className="pointer-events-auto absolute top-0 left-0 cursor-crosshair touch-none"
      width={size.width * scale}
      height={size.height * scale}
      onMouseDown={(e) => {
        // Don't start selecting text.
        e.preventDefault();
      }}
      {...props}
    >
      {children}
    </svg>
  );
}
