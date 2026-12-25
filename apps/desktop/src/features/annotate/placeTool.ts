// Placing what a tool makes with a click or the Enter key.
import type { AnnotationStyle } from "@/lib/annotationStyle";
import { styledKind } from "@/lib/annotationStyle";
import type { Point } from "@/lib/ipc";
import { useAnnotateStore, type Addition } from "@/stores/annotate";
import {
  boxAround,
  draggedShape,
  noteRect,
  placedStamp,
  textRect,
  type PageBounds,
} from "./drawing";
import type { Tool } from "./tools";

/** Size of a shape placed without dragging, in points. */
const SHAPE_SIZE = { width: 120, height: 80 };

/** Adds an annotation, then goes back to the Select tool with it selected. */
export async function addAndSelect(
  docId: number,
  page: number,
  addition: Addition,
  imagePath?: string,
): Promise<void> {
  const { setTool, add } = useAnnotateStore.getState();
  setTool(null);
  const id = await add(docId, page, addition, imagePath);
  const { selected, tool, select } = useAnnotateStore.getState();
  // The user may have gone on to something else meanwhile.
  if (id !== null && !selected && !tool) select({ docId, page, id });
}

/** Opens the editor for a new note at a point. */
export function startNote(docId: number, page: number, at: Point, bounds: PageBounds): void {
  const { styles, setTool, setEditor } = useAnnotateStore.getState();
  const rect = noteRect(at, bounds);
  setTool(null);
  setEditor({ docId, page, kind: "note", id: null, rect, style: styles.note, text: "" });
}

/** Opens the editor for a new text box in the area that was dragged. */
export function startText(
  docId: number,
  page: number,
  from: Point,
  to: Point,
  bounds: PageBounds,
): void {
  const { styles, setTool, setEditor } = useAnnotateStore.getState();
  const style = styles.freeText;
  const rect = textRect(from, to, style, bounds);
  setTool(null);
  setEditor({ docId, page, kind: "freeText", id: null, rect, style, text: "" });
}

/** A polygon or line through points, in a tool's style. */
export function throughPoints(
  tool: "polygon" | "polyLine",
  style: AnnotationStyle,
  points: Point[],
): Addition {
  const { color, opacity } = style;
  const kind =
    tool === "polygon"
      ? ({ type: tool, points, width: 0, fill: null } as const)
      : ({ type: tool, points, width: 0 } as const);
  return { kind: styledKind(kind, style), color, opacity };
}

/** Puts what a tool makes at a point, in its usual size. False for tools that need a drag. */
export function placeAt(
  docId: number,
  page: number,
  tool: Tool,
  at: Point,
  bounds: PageBounds,
): boolean {
  const { styles, stamp } = useAnnotateStore.getState();
  const { x, y, width, height } = boxAround(at, SHAPE_SIZE.width, SHAPE_SIZE.height, bounds);
  const [left, right] = [
    { x, y: y + height / 2 },
    { x: x + width, y: y + height / 2 },
  ];
  switch (tool) {
    case "note":
      startNote(docId, page, at, bounds);
      return true;
    case "freeText":
      startText(docId, page, at, at, bounds);
      return true;
    case "stamp": {
      const { addition, imagePath } = placedStamp(stamp, styles.stamp, at, bounds);
      void addAndSelect(docId, page, addition, imagePath);
      return true;
    }
    case "square":
    case "circle": {
      const to = { x: x + width, y: y + height };
      void addAndSelect(docId, page, draggedShape(tool, styles[tool], { x, y }, to, false));
      return true;
    }
    case "line":
    case "arrow":
      void addAndSelect(docId, page, draggedShape(tool, styles[tool], left, right, false));
      return true;
    case "polygon":
    case "polyLine": {
      const top = { x: x + width / 2, y };
      const base = [
        { x, y: y + height },
        { x: x + width, y: y + height },
      ];
      const points = [...base.slice(0, 1), top, ...base.slice(1)];
      void addAndSelect(docId, page, throughPoints(tool, styles[tool], points));
      return true;
    }
    default:
      return false;
  }
}
