import { useTranslation } from "react-i18next";
import { IconButton } from "@/components/ui/IconButton";
import { Menu, MenuItem } from "@/components/ui/Menu";
import { colorsFor } from "@/lib/annotationStyle";
import { cn } from "@/lib/cn";
import type { Color } from "@/lib/ipc";
import { MARK_COLOR_CLASSES, MARK_COLOR_VALUES, cssColor, namedColor } from "@/lib/markColors";

export interface ColorMenuProps {
  palette: "light" | "pen";
  value: Color;
  onValueChange: (color: Color) => void;
}

/** A round swatch that opens a menu of colors. */
export function ColorMenu({ palette, value, onValueChange }: ColorMenuProps) {
  const { t } = useTranslation();
  const current = namedColor(value);
  return (
    <Menu
      trigger={
        <IconButton
          size="sm"
          label={t("annotate.color")}
          icon={
            <span
              className="size-4 rounded-pill border border-line-strong"
              style={{ backgroundColor: cssColor(value) }}
            />
          }
        />
      }
    >
      {colorsFor(palette).map((color) => (
        <MenuItem
          key={color}
          checked={color === current}
          onSelect={() => {
            onValueChange(MARK_COLOR_VALUES[color]);
          }}
        >
          <span className="flex items-center gap-2">
            <span
              aria-hidden
              className={cn(
                "size-4 rounded-pill border border-line-strong",
                MARK_COLOR_CLASSES[color],
              )}
            />
            {t(`annotate.colors.${color}`)}
          </span>
        </MenuItem>
      ))}
    </Menu>
  );
}
