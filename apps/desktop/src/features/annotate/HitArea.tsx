import type { Annotation } from "@/lib/ipc";
import { smoothPath, straightPath } from "./geometry";

/** Thinnest area that can be clicked, in CSS px. */
const MIN_HIT_PX = 12;

export type HitAreaProps = Pick<Annotation, "kind" | "rect"> & {
  scale: number;
  interactive: boolean;
};

/** The invisible area that reacts to the pointer. */
export function HitArea({ kind, rect, scale, interactive }: HitAreaProps) {
  const box = {
    x: rect.x * scale,
    y: rect.y * scale,
    width: rect.width * scale,
    height: rect.height * scale,
  };
  const line = (width: number, filled: boolean) => ({
    strokeWidth: Math.max(MIN_HIT_PX, width * scale),
    // Text inside an outline can still be selected.
    pointerEvents: !interactive ? "none" : filled ? "all" : "stroke",
    className: "fill-transparent stroke-transparent",
  });
  switch (kind.type) {
    case "square":
      return <rect {...box} {...line(kind.width, kind.fill !== null)} />;
    case "circle":
      return (
        <ellipse
          cx={box.x + box.width / 2}
          cy={box.y + box.height / 2}
          rx={box.width / 2}
          ry={box.height / 2}
          {...line(kind.width, kind.fill !== null)}
        />
      );
    case "ink":
      return (
        <path
          d={kind.strokes.map((s) => smoothPath(s, scale)).join("")}
          {...line(kind.width, false)}
        />
      );
    case "line":
      return (
        <path d={straightPath([kind.start, kind.end], scale, false)} {...line(kind.width, false)} />
      );
    case "polygon":
      return (
        <path
          d={straightPath(kind.points, scale, true)}
          {...line(kind.width, kind.fill !== null)}
        />
      );
    case "polyLine":
      return <path d={straightPath(kind.points, scale, false)} {...line(kind.width, false)} />;
    default:
      return (
        <rect {...box} pointerEvents={interactive ? "all" : "none"} className="fill-transparent" />
      );
  }
}
