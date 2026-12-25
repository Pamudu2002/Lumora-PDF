import { MessageSquare } from "lucide-react";
import { nameOfKind } from "@/features/annotate/tools";
import { TOOL_ICONS } from "@/features/annotate/toolIcons";
import type { Annotation } from "@/lib/ipc";
import { cssColor } from "@/lib/markColors";

/** A swatch for highlights and the tool's icon for everything else. */
export function CommentIcon({ annotation }: { annotation: Annotation }) {
  const { kind, color } = annotation;
  const name = nameOfKind(kind);
  if (name === "highlight" && color) {
    return (
      <span
        aria-hidden
        className="size-3 flex-none rounded-[2px] border border-line-strong"
        style={{ backgroundColor: cssColor(color) }}
      />
    );
  }
  const Icon = name === "other" ? MessageSquare : TOOL_ICONS[name];
  return (
    <span aria-hidden className="grid size-4 flex-none place-items-center text-ink-muted">
      <Icon size={14} strokeWidth={1.75} />
    </span>
  );
}
