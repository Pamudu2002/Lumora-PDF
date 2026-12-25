import { Copy, MessageSquare, Trash2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import { IconButton } from "@/components/ui/IconButton";
import { fieldsOf, paletteOf, styleOf } from "@/lib/annotationStyle";
import type { Annotation } from "@/lib/ipc";
import { useAnnotateStore } from "@/stores/annotate";
import { ColorMenu } from "./ColorMenu";
import { copyText, hasText } from "./copyText";
import { openEditor } from "./openEditor";
import { useAnnotationName } from "./useAnnotationName";

const ICON = { size: 16, strokeWidth: 1.75 } as const;

export interface SelectionPopoverProps {
  docId: number;
  annotation: Annotation;
}

/** The small bar above the selected annotation. */
export function SelectionPopover({ docId, annotation }: SelectionPopoverProps) {
  const { t } = useTranslation();
  const name = useAnnotationName(annotation.kind);
  const restyle = useAnnotateStore((s) => s.restyle);
  const remove = useAnnotateStore((s) => s.remove);
  const { id, page, kind, editable } = annotation;
  const target = { docId, page, id };
  return (
    <div
      role="toolbar"
      aria-label={t("annotate.actions", { name })}
      data-annotation-ui
      className="flex gap-0.5 rounded-lg border border-line bg-surface-raised p-1 shadow-popover"
    >
      {editable && fieldsOf(kind.type).includes("color") ? (
        <ColorMenu
          palette={paletteOf(kind)}
          value={styleOf(annotation).color}
          onValueChange={(color) => void restyle(target, { color })}
        />
      ) : null}
      {editable ? (
        <IconButton
          size="sm"
          label={kind.type === "freeText" ? t("annotate.editText") : t("annotate.comment")}
          shortcut="Enter"
          icon={<MessageSquare {...ICON} />}
          onClick={() => {
            openEditor(docId, annotation);
          }}
        />
      ) : null}
      {hasText(annotation) ? (
        <IconButton
          size="sm"
          label={t("annotate.copyText")}
          icon={<Copy {...ICON} />}
          onClick={() => void copyText(docId, annotation)}
        />
      ) : null}
      {editable ? (
        <IconButton
          size="sm"
          label={t("annotate.delete", { name: name.toLowerCase() })}
          shortcut="Delete"
          icon={<Trash2 {...ICON} />}
          onClick={() => void remove(target)}
        />
      ) : null}
    </div>
  );
}
