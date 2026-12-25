import type { DocLayout } from "@/features/viewer/layout";
import type { PageSize, Rect } from "@/lib/ipc";
import { selectSelectedAnnotation, useAnnotateStore } from "@/stores/annotate";
import { hasText } from "./copyText";
import { frameOf } from "./geometry";
import { NoteEditor } from "./NoteEditor";
import { shownRect, type PageFrame } from "./pagePoint";
import { SelectionPopover } from "./SelectionPopover";

/** Space between an annotation and what is shown next to it, in CSS px. */
const GAP_PX = 14;
/** Room needed above an annotation for the bar. */
const BAR_PX = 40 + GAP_PX;
/** Half the width of the bar and of the note editor. */
const HALF_BAR_PX = 76;
const HALF_NOTE_PX = 132;

export interface PageOverlayProps {
  docId: number;
  layout: DocLayout;
  sizes: PageSize[];
  rotation: PageFrame["rotation"];
  scale: number;
  /** The scroll position, to keep the bar in view. */
  top: number;
}

/** What floats next to an annotation, upright in every view rotation: its bar or a note's editor. */
export function PageOverlay({ docId, layout, sizes, rotation, scale, top }: PageOverlayProps) {
  const annotation = useAnnotateStore((s) =>
    s.selected?.docId === docId ? selectSelectedAnnotation(s) : null,
  );
  const editor = useAnnotateStore((s) => (s.editor?.docId === docId ? s.editor : null));
  const busy = useAnnotateStore(
    (s) => s.dragging !== null || s.nudged !== null || s.tool !== null || s.group !== "annotate",
  );

  /** A rectangle of a page, in the scrolled document. */
  const placed = (page: number, rect: Rect): Rect | null => {
    const [box, size] = [layout.pages[page], sizes[page]];
    if (!box || !size) return null;
    const bounds = { width: size.widthPt, height: size.heightPt };
    const shown = shownRect(rect, { size: bounds, rotation, scale });
    return { ...shown, x: box.x + shown.x, y: box.y + shown.y };
  };
  const centered = (r: Rect, half: number) =>
    Math.max(half, Math.min(layout.width - half, r.x + r.width / 2));

  if (editor) {
    const at = editor.kind === "note" ? placed(editor.page, editor.rect) : null;
    if (!at) return null;
    return (
      <div
        className="absolute z-10 -translate-x-1/2"
        style={{ left: centered(at, HALF_NOTE_PX), top: at.y + at.height + GAP_PX }}
      >
        <NoteEditor key={editor.id ?? "new"} editor={editor} />
      </div>
    );
  }

  const at = annotation && !busy ? placed(annotation.page, frameOf(annotation)) : null;
  if (!annotation || !at || !(annotation.editable || hasText(annotation))) return null;
  const above = at.y - BAR_PX >= top;
  return (
    <div
      className="absolute z-10 -translate-x-1/2"
      style={{
        left: centered(at, HALF_BAR_PX),
        top: above ? at.y - BAR_PX : at.y + at.height + GAP_PX,
      }}
    >
      <SelectionPopover docId={docId} annotation={annotation} />
    </div>
  );
}
