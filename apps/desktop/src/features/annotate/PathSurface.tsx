import { useEffect, useRef, useState } from "react";
import type { Point } from "@/lib/ipc";
import { useAnnotateStore } from "@/stores/annotate";
import { AnnotationPreview } from "./AnnotationPreview";
import { DrawSurface } from "./DrawSurface";
import { snapped } from "./geometry";
import type { SurfaceProps } from "./InkSurface";
import { onPage, pagePoint } from "./pagePoint";
import { addAndSelect, throughPoints } from "./placeTool";

/** Clicks this close to a corner, in CSS px, mean that corner. */
const NEAR_PX = 8;

export interface PathSurfaceProps extends SurfaceProps {
  tool: "polygon" | "polyLine";
}

/**
 * Polygons and connected lines: each click adds a corner. A double-click, Enter or a click on the
 * first corner finishes, Backspace takes the last corner back and Escape starts over.
 */
export function PathSurface({ docId, page, frame, tool }: PathSurfaceProps) {
  const style = useAnnotateStore((s) => s.styles[tool]);
  const [points, setPoints] = useState<Point[]>([]);
  const [hover, setHover] = useState<Point | null>(null);
  const { scale } = frame;
  const near = (a: Point | undefined, b: Point) =>
    a !== undefined && Math.hypot(a.x - b.x, a.y - b.y) * scale < NEAR_PX;

  const finish = (corners: Point[]) => {
    if (corners.length < (tool === "polygon" ? 3 : 2)) return;
    setPoints([]);
    void addAndSelect(docId, page, throughPoints(tool, style, corners));
  };

  const onKey = (e: KeyboardEvent) => {
    const actions: Partial<Record<string, () => void>> = {
      Enter: () => {
        finish(points);
      },
      Escape: () => {
        setPoints([]);
      },
      Backspace: () => {
        setPoints(points.slice(0, -1));
      },
    };
    const action = actions[e.key];
    if (points.length === 0 || !action) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    action();
  };
  const latest = useRef(onKey);
  useEffect(() => {
    latest.current = onKey;
  });
  useEffect(() => {
    const listener = (e: KeyboardEvent) => {
      latest.current(e);
    };
    // Before the app's own shortcuts see the key.
    window.addEventListener("keydown", listener, true);
    return () => {
      window.removeEventListener("keydown", listener, true);
    };
  }, []);

  const last = points.at(-1);
  const drawn = hover && last ? [...points, hover] : points;
  return (
    <DrawSurface
      frame={frame}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        const p = onPage(pagePoint(e.currentTarget, e, frame), frame);
        const next = e.shiftKey && last ? onPage(snapped(last, p), frame) : p;
        if (points.length > 2 && near(points[0], next)) {
          // Back at the start: a polygon is done, a line gets its last corner there.
          const first = points.slice(0, 1);
          finish(tool === "polygon" ? points : [...points, ...first]);
        } else if (!near(last, next)) {
          setPoints([...points, next]);
        }
      }}
      onPointerMove={(e) => {
        const p = onPage(pagePoint(e.currentTarget, e, frame), frame);
        setHover(e.shiftKey && last ? onPage(snapped(last, p), frame) : p);
      }}
      onPointerLeave={() => {
        setHover(null);
      }}
      onDoubleClick={() => {
        finish(points);
      }}
    >
      {drawn.length > 1 ? (
        <AnnotationPreview
          kind={{ type: "polyLine", points: drawn, width: Math.max(style.width, 1) }}
          rect={null}
          color={style.color}
          opacity={style.opacity}
          scale={scale}
        />
      ) : null}
      {points.map((p, i) => (
        <circle
          key={i}
          cx={p.x * scale}
          cy={p.y * scale}
          r={4}
          className="fill-surface stroke-brand"
          strokeWidth={1.5}
        />
      ))}
    </DrawSurface>
  );
}
