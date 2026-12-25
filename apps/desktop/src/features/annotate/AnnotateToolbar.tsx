import { MousePointer2, SlidersHorizontal } from "lucide-react";
import { useTranslation } from "react-i18next";
import { IconButton } from "@/components/ui/IconButton";
import { Kbd } from "@/components/ui/Kbd";
import { selectSelectedAnnotation, useAnnotateStore } from "@/stores/annotate";
import { useUiStore } from "@/stores/ui";
import { ShapesMenu } from "./ShapesMenu";
import { StampMenu } from "./StampMenu";
import { ToolButton } from "./ToolButton";
import { TOOL_ICONS } from "./toolIcons";
import { MARKUP_TOOLS, shortcutOf, type Tool } from "./tools";

const ICON = { size: 18, strokeWidth: 1.75 } as const;

function iconOf(tool: Tool) {
  const Icon = TOOL_ICONS[tool];
  return <Icon {...ICON} />;
}

export interface AnnotateToolbarProps {
  docId: number;
}

/** The secondary toolbar of the Annotate group: the tools, and what to do with the one in use. */
export function AnnotateToolbar({ docId }: AnnotateToolbarProps) {
  const { t } = useTranslation();
  const tool = useAnnotateStore((s) => s.tool);
  const setTool = useAnnotateStore((s) => s.setTool);
  const locked = useAnnotateStore((s) => selectSelectedAnnotation(s)?.editable === false);
  const propertiesOpen = useUiStore((s) => s.propertiesOpen);
  const setPropertiesOpen = useUiStore((s) => s.setPropertiesOpen);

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
        <ToolButton
          key={item.tool}
          docId={docId}
          tool={item.tool}
          icon={iconOf(item.tool)}
          colored
        />
      ))}
      <Divider />
      <ToolButton docId={docId} tool="note" icon={iconOf("note")} />
      <ToolButton docId={docId} tool="freeText" icon={iconOf("freeText")} />
      <ToolButton docId={docId} tool="ink" icon={iconOf("ink")} colored />
      <ShapesMenu />
      <ToolButton docId={docId} tool="arrow" icon={iconOf("arrow")} />
      <StampMenu docId={docId} />
      <ToolButton docId={docId} tool="eraser" icon={iconOf("eraser")} />
      <span className="ml-2 flex min-w-0 flex-1 items-center gap-1.5 text-label text-ink-muted">
        <span className="truncate">
          {locked ? t("annotate.hintLocked") : t(`annotate.hints.${tool ?? "select"}`)}
        </span>
        {tool ? <Kbd>{shortcutOf(tool)}</Kbd> : null}
      </span>
      <IconButton
        label={t("annotate.properties")}
        icon={<SlidersHorizontal {...ICON} />}
        active={propertiesOpen}
        onClick={() => {
          setPropertiesOpen(!propertiesOpen);
        }}
      />
    </div>
  );
}

function Divider() {
  return <span aria-hidden className="mx-1.5 h-5 w-px flex-none bg-line" />;
}
