import type { Annotation } from "@/lib/ipc";
import { DragSurface } from "./DragSurface";
import { EraserSurface } from "./EraserSurface";
import { InkSurface } from "./InkSurface";
import type { PageFrame } from "./pagePoint";
import { PathSurface } from "./PathSurface";
import { isMarkupTool, type Tool } from "./tools";

export interface DrawLayerProps {
  docId: number;
  page: number;
  tool: Tool;
  frame: PageFrame;
  /** The annotations already on the page. */
  items: Annotation[];
}

/** Covers a page while a drawing tool is in use, so the pointer draws instead of selecting text. */
export function DrawLayer({ docId, page, tool, frame, items }: DrawLayerProps) {
  const shared = { docId, page, frame };
  if (isMarkupTool(tool)) return null;
  switch (tool) {
    case "ink":
      return <InkSurface {...shared} />;
    case "eraser":
      return <EraserSurface {...shared} items={items} />;
    case "polygon":
    case "polyLine":
      return <PathSurface key={tool} {...shared} tool={tool} />;
    default:
      return <DragSurface key={tool} {...shared} tool={tool} />;
  }
}
