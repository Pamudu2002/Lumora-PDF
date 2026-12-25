import type { AnnotationKind, Color, Point, Rect } from "@/lib/ipc";
import { cssColor } from "@/lib/markColors";
import { FrameRect } from "./FrameRect";
import { endingShape, smoothPath, straightPath } from "./geometry";

export interface AnnotationPreviewProps {
  kind: AnnotationKind;
  rect: Rect | null;
  color: Color;
  opacity: number;
  scale: number;
}

/**
 * An SVG drawing of an annotation, close to what the engine makes of it. Shown while drawing and
 * dragging, until the page itself has been drawn again. Goes inside an `<svg>`.
 */
export function AnnotationPreview({ kind, rect, color, opacity, scale }: AnnotationPreviewProps) {
  const stroke = cssColor(color);
  const line = (width: number, fill: Color | null = null) => ({
    stroke: width > 0 ? stroke : "none",
    strokeWidth: width * scale,
    strokeLinecap: "round" as const,
    strokeLinejoin: "round" as const,
    fill: fill ? cssColor(fill) : "none",
    opacity,
  });

  switch (kind.type) {
    case "ink":
      return (
        <g {...line(kind.width)}>
          {kind.strokes.map((s, i) => (
            <path key={i} d={smoothPath(s, scale)} />
          ))}
        </g>
      );
    case "square":
    case "circle": {
      if (!rect) return null;
      const inset = Math.min(kind.width, rect.width, rect.height) / 2;
      const [w, h] = [rect.width - inset * 2, rect.height - inset * 2].map((v) => v * scale);
      const [x, y] = [(rect.x + inset) * scale, (rect.y + inset) * scale];
      if (w === undefined || h === undefined) return null;
      return kind.type === "square" ? (
        <rect x={x} y={y} width={w} height={h} {...line(kind.width, kind.fill)} />
      ) : (
        <ellipse
          cx={x + w / 2}
          cy={y + h / 2}
          rx={w / 2}
          ry={h / 2}
          {...line(kind.width, kind.fill)}
        />
      );
    }
    case "polygon":
      return <path d={straightPath(kind.points, scale, true)} {...line(kind.width, kind.fill)} />;
    case "polyLine":
      return <path d={straightPath(kind.points, scale, false)} {...line(kind.width)} />;
    case "line": {
      const ending = (shape: { points: Point[]; closed: boolean } | null) =>
        shape ? (
          <path
            d={straightPath(shape.points, scale, shape.closed)}
            fill={shape.closed ? stroke : "none"}
          />
        ) : null;
      return (
        <g {...line(kind.width)}>
          <path d={straightPath([kind.start, kind.end], scale, false)} />
          {ending(endingShape(kind.startEnding, kind.start, kind.end, kind.width))}
          {ending(endingShape(kind.endEnding, kind.end, kind.start, kind.width))}
        </g>
      );
    }
    case "note":
      return rect ? (
        <rect
          x={rect.x * scale}
          y={rect.y * scale}
          width={rect.width * scale}
          height={rect.height * scale}
          rx={3 * scale}
          fill={stroke}
          opacity={opacity}
          className="stroke-line-strong"
        />
      ) : null;
    case "freeText":
    case "stamp":
      return rect ? <FrameRect rect={rect} scale={scale} /> : null;
    default:
      return null;
  }
}
