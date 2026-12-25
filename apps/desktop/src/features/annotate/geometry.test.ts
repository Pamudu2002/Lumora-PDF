import { describe, expect, it } from "vitest";
import {
  boxBetween,
  endingShape,
  frameOf,
  keptOnPage,
  resizeRect,
  smoothPath,
  smoothStroke,
  snapped,
  squared,
  stretched,
  strokeHit,
} from "./geometry";

const box = { x: 10, y: 20, width: 100, height: 50 };

describe("annotation geometry", () => {
  it("resizes from any side and keeps the opposite one in place", () => {
    expect(resizeRect(box, "se", 10, 5, false)).toEqual({ x: 10, y: 20, width: 110, height: 55 });
    expect(resizeRect(box, "nw", 10, 5, false)).toEqual({ x: 20, y: 25, width: 90, height: 45 });
    expect(resizeRect(box, "w", -10, 99, false)).toEqual({ x: 0, y: 20, width: 110, height: 50 });
    // Never turns inside out.
    expect(resizeRect(box, "e", -500, 0, false)).toMatchObject({ x: 10, width: 4 });
  });

  it("keeps proportions when asked", () => {
    expect(resizeRect(box, "se", 100, 3, true)).toEqual({ x: 10, y: 20, width: 200, height: 100 });
    expect(resizeRect(box, "nw", 50, 0, true)).toEqual({ x: 60, y: 45, width: 50, height: 25 });
  });

  it("helps to draw squares and straight lines", () => {
    expect(squared({ x: 0, y: 0 }, { x: 30, y: -10 })).toEqual({ x: 30, y: -30 });
    const level = snapped({ x: 0, y: 0 }, { x: 100, y: 8 });
    expect(level.y).toBeCloseTo(0);
    expect(boxBetween({ x: 5, y: 9 }, { x: 1, y: 2 })).toEqual({ x: 1, y: 2, width: 4, height: 7 });
  });

  it("stretches drawings, also ones without height", () => {
    const line = {
      type: "polyLine" as const,
      points: [
        { x: 0, y: 5 },
        { x: 10, y: 5 },
      ],
      width: 1,
    };
    const from = frameOf({ kind: line, rect: box });
    expect(from).toEqual({ x: 0, y: 5, width: 10, height: 0 });
    expect(stretched(line, from, { x: 0, y: 5, width: 20, height: 4 })).toMatchObject({
      points: [
        { x: 0, y: 5 },
        { x: 20, y: 5 },
      ],
    });
  });

  it("keeps moved boxes on the page", () => {
    const page = { width: 200, height: 100 };
    expect(keptOnPage({ x: -50, y: 60 }, box, page)).toEqual({ x: -10, y: 30 });
    expect(keptOnPage({ x: 5, y: 5 }, box, page)).toEqual({ x: 5, y: 5 });
    // A box that is already outside may come back but not go further.
    expect(keptOnPage({ x: -5, y: 0 }, { ...box, x: -20 }, page).x).toBeCloseTo(0);
  });

  it("smooths strokes without moving their ends", () => {
    const jittery = Array.from({ length: 50 }, (_, i) => ({ x: i * 2, y: i % 2 ? 0.4 : 0 }));
    const smooth = smoothStroke(jittery);
    expect(smooth.length).toBeLessThan(10);
    expect(smooth[0]).toEqual(jittery[0]);
    expect(smooth.at(-1)).toEqual(jittery.at(-1));
    expect(smoothStroke([{ x: 1, y: 1 }])).toEqual([{ x: 1, y: 1 }]);
    expect(smoothPath([{ x: 1, y: 2 }], 2)).toBe("M2 4l0 0");
    expect(smoothPath(jittery.slice(0, 3), 1).match(/C/g)).toHaveLength(2);
  });

  it("finds strokes near the eraser, however fast it moves", () => {
    const stroke = [
      { x: 0, y: 0 },
      { x: 100, y: 0 },
    ];
    expect(strokeHit(stroke, { x: 50, y: 3 }, { x: 50, y: 3 }, 4)).toBe(true);
    expect(strokeHit(stroke, { x: 50, y: 30 }, { x: 50, y: 20 }, 4)).toBe(false);
    expect(strokeHit(stroke, { x: 50, y: 30 }, { x: 50, y: -30 }, 4)).toBe(true);
  });

  it("points arrows away from the line", () => {
    const arrow = endingShape("openArrow", { x: 100, y: 0 }, { x: 0, y: 0 }, 1);
    expect(arrow?.points[1]).toEqual({ x: 100, y: 0 });
    expect(arrow?.points[0]?.x).toBe(92);
    expect(endingShape("none", { x: 1, y: 0 }, { x: 0, y: 0 }, 1)).toBeNull();
  });
});
