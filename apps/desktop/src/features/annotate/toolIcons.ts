import {
  Circle,
  Eraser,
  Highlighter,
  MoveUpRight,
  Pencil,
  Pentagon,
  Slash,
  Square,
  Stamp,
  StickyNote,
  Strikethrough,
  Type,
  Underline,
  Waypoints,
  type LucideIcon,
} from "lucide-react";
import { SquigglyIcon } from "./SquigglyIcon";
import type { Tool } from "./tools";

/** The icon of each tool, also used for the annotations it makes. */
export const TOOL_ICONS: Record<Tool, LucideIcon | typeof SquigglyIcon> = {
  highlight: Highlighter,
  underline: Underline,
  strikeOut: Strikethrough,
  squiggly: SquigglyIcon,
  note: StickyNote,
  freeText: Type,
  ink: Pencil,
  square: Square,
  circle: Circle,
  line: Slash,
  arrow: MoveUpRight,
  polygon: Pentagon,
  polyLine: Waypoints,
  stamp: Stamp,
  eraser: Eraser,
};
