import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { IconButton } from "@/components/ui/IconButton";
import { cssColor } from "@/lib/markColors";
import { styledTool, useAnnotateStore } from "@/stores/annotate";
import { chooseTool } from "./markSelection";
import { shortcutOf, type Tool } from "./tools";

export interface ToolButtonProps {
  docId: number;
  tool: Tool;
  icon: ReactNode;
  /** Shows the tool's color as a bar under the icon. */
  colored?: boolean;
}

/** A tool in the Annotate toolbar. */
export function ToolButton({ docId, tool, icon, colored = false }: ToolButtonProps) {
  const { t } = useTranslation();
  const active = useAnnotateStore((s) => s.tool === tool);
  const styled = styledTool(tool);
  const color = useAnnotateStore((s) => (styled ? s.styles[styled].color : null));
  return (
    <span className="relative inline-flex">
      <IconButton
        label={t(`annotate.${tool}`)}
        shortcut={shortcutOf(tool)}
        icon={icon}
        active={active}
        // Keep the text selection, so the tool can mark it.
        onMouseDown={(e) => {
          e.preventDefault();
        }}
        onClick={() => {
          chooseTool(docId, tool);
        }}
      />
      {colored && color ? (
        <span
          aria-hidden
          className="pointer-events-none absolute inset-x-[9px] bottom-1 h-[3px] rounded-[2px]"
          style={{ backgroundColor: cssColor(color) }}
        />
      ) : null}
    </span>
  );
}
