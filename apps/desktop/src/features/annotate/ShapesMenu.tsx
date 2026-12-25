import { useState } from "react";
import { useTranslation } from "react-i18next";
import { IconButton } from "@/components/ui/IconButton";
import { Menu, MenuItem } from "@/components/ui/Menu";
import { useAnnotateStore } from "@/stores/annotate";
import { SHAPE_TOOLS, type ShapeTool } from "./tools";
import { TOOL_ICONS } from "./toolIcons";

/** The Shapes button: a menu of shapes, showing the one used last. */
export function ShapesMenu() {
  const { t } = useTranslation();
  const setTool = useAnnotateStore((s) => s.setTool);
  const current = useAnnotateStore((s) => SHAPE_TOOLS.find((x) => x.tool === s.tool)?.tool);
  const [last, setLast] = useState<ShapeTool>("square");
  const Icon = TOOL_ICONS[current ?? last];
  return (
    <Menu
      trigger={
        <IconButton
          label={t("annotate.shapes")}
          icon={<Icon size={18} strokeWidth={1.75} />}
          active={current !== undefined}
        />
      }
    >
      {SHAPE_TOOLS.map(({ tool, shortcut }) => {
        const ItemIcon = TOOL_ICONS[tool];
        return (
          <MenuItem
            key={tool}
            shortcut={shortcut}
            checked={tool === current}
            onSelect={() => {
              setLast(tool);
              setTool(tool);
            }}
          >
            <span className="flex items-center gap-2">
              <ItemIcon size={16} strokeWidth={1.75} aria-hidden />
              {t(`annotate.${tool}`)}
            </span>
          </MenuItem>
        );
      })}
    </Menu>
  );
}
