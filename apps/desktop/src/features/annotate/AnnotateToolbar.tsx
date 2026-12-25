import { Highlighter, MousePointer2, Strikethrough, Trash2, Underline } from "lucide-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { ColorPicker } from "@/components/ui/ColorPicker";
import { IconButton } from "@/components/ui/IconButton";
import { Kbd } from "@/components/ui/Kbd";
import { cn } from "@/lib/cn";
import type { MarkupStyle } from "@/lib/ipc";
import { MARK_COLOR_CLASSES, colorsFor, namedColor } from "@/lib/markColors";
import { selectSelectedMarkup, useAnnotateStore } from "@/stores/annotate";
import { chooseTool } from "./markSelection";
import { SquigglyIcon } from "./SquigglyIcon";
import { MARKUP_TOOLS } from "./tools";

const ICON = { size: 18, strokeWidth: 1.75 } as const;

const TOOL_ICONS: Record<MarkupStyle, ReactNode> = {
  highlight: <Highlighter {...ICON} />,
  underline: <Underline {...ICON} />,
  strikeOut: <Strikethrough {...ICON} />,
  squiggly: <SquigglyIcon {...ICON} />,
};

export interface AnnotateToolbarProps {
  docId: number;
}

/**
 * The secondary toolbar of the Annotate group: the markup tools, and the color of the tool in use
 * or of the annotation picked on the page.
 */
export function AnnotateToolbar({ docId }: AnnotateToolbarProps) {
  const { t } = useTranslation();
  const tool = useAnnotateStore((s) => s.tool);
  const colors = useAnnotateStore((s) => s.colors);
  const selected = useAnnotateStore((s) => s.selected);
  const markup = useAnnotateStore(selectSelectedMarkup);
  const setTool = useAnnotateStore((s) => s.setTool);
  const setColor = useAnnotateStore((s) => s.setColor);
  const recolor = useAnnotateStore((s) => s.recolor);
  const remove = useAnnotateStore((s) => s.remove);

  const current = MARKUP_TOOLS.find((item) => item.style === tool);
  const target = markup && selected?.docId === docId ? selected : null;
  const style = target ? markup?.style : tool;
  const locked = target !== null && markup?.editable === false;

  return (
    <div
      role="toolbar"
      aria-label={t("annotate.label")}
      className="flex h-subtoolbar flex-none items-center gap-0.5 border-b border-line bg-surface px-2"
    >
      <IconButton
        label={t("annotate.select")}
        shortcut="V"
        icon={<MousePointer2 {...ICON} />}
        active={tool === null}
        onClick={() => {
          setTool(null);
        }}
      />
      <Divider />
      {MARKUP_TOOLS.map((item) => (
        <span key={item.style} className="relative inline-flex">
          <IconButton
            label={t(`annotate.${item.style}`)}
            shortcut={item.shortcut}
            icon={TOOL_ICONS[item.style]}
            active={tool === item.style}
            // Keep the text selection, so the tool can mark it.
            onMouseDown={(e) => {
              e.preventDefault();
            }}
            onClick={() => {
              chooseTool(docId, item.style);
            }}
          />
          <span
            aria-hidden
            className={cn(
              "pointer-events-none absolute inset-x-[9px] bottom-1 h-[3px] rounded-[2px]",
              MARK_COLOR_CLASSES[colors[item.style]],
            )}
          />
        </span>
      ))}
      <Divider />
      {style && !locked ? (
        <ColorPicker
          label={t("annotate.colorOf", { name: t(`annotate.${style}`) })}
          value={target ? namedColor(markup?.color ?? null) : colors[style]}
          options={colorsFor(style).map((color) => ({
            value: color,
            label: t(`annotate.colors.${color}`),
            className: MARK_COLOR_CLASSES[color],
          }))}
          onValueChange={(color) => {
            if (target) void recolor(target, color);
            else setColor(style, color);
          }}
        />
      ) : null}
      {target && markup && !locked ? (
        <IconButton
          className="ml-2"
          label={t("annotate.delete", { name: t(`annotate.${markup.style}`).toLowerCase() })}
          shortcut="Delete"
          icon={<Trash2 {...ICON} />}
          onClick={() => void remove(target)}
        />
      ) : null}
      {target && !locked ? null : (
        <span className="ml-2 flex min-w-0 items-center gap-1.5 truncate text-label text-ink-muted">
          {locked ? t("annotate.hintLocked") : t(current?.hint ?? "annotate.hintSelect")}
          {current && !locked ? <Kbd>{current.shortcut}</Kbd> : null}
        </span>
      )}
    </div>
  );
}

function Divider() {
  return <span aria-hidden className="mx-1.5 h-5 w-px flex-none bg-line" />;
}
