import { Copy, FileOutput, RotateCw, Trash2, X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { IconButton } from "@/components/ui/IconButton";
import type { OpenDocument } from "@/lib/ipc";
import { useOrganizeStore, useSelectedPages } from "@/stores/organize";
import { deletePages, duplicatePages, extractSelected, rotatePages } from "./pageActions";
import { NO_SELECTION } from "./selection";

const ICON = { size: 16, strokeWidth: 1.75, "aria-hidden": true } as const;

export interface SelectionBarProps {
  doc: OpenDocument;
}

/** What can be done with the selected pages, floating over the grid. */
export function SelectionBar({ doc }: SelectionBarProps) {
  const { t } = useTranslation();
  const select = useOrganizeStore((s) => s.select);
  const count = useSelectedPages(doc.id).length;
  if (count === 0) return null;
  return (
    <div
      role="toolbar"
      aria-label={t("organize.actions")}
      className="absolute bottom-5 left-1/2 flex -translate-x-1/2 items-center gap-1.5 rounded-pill border border-line bg-surface-raised py-1.5 pr-2 pl-4 shadow-popover"
    >
      <span aria-live="polite" className="mr-1.5 text-body font-semibold whitespace-nowrap">
        {t("organize.selected", { count })}
      </span>
      <Button size="sm" variant="ghost" onClick={() => void rotatePages(doc.id, 90)}>
        <RotateCw {...ICON} />
        {t("organize.rotate")}
      </Button>
      <Button size="sm" variant="ghost" onClick={() => void extractSelected(doc)}>
        <FileOutput {...ICON} />
        {t("organize.extract")}
      </Button>
      <Button size="sm" variant="ghost" onClick={() => void duplicatePages(doc.id)}>
        <Copy {...ICON} />
        {t("organize.duplicate")}
      </Button>
      <Button size="sm" variant="danger" onClick={() => void deletePages(doc)}>
        <Trash2 {...ICON} />
        {t("organize.delete")}
      </Button>
      <IconButton
        size="sm"
        label={t("organize.clearSelection")}
        shortcut="Esc"
        icon={<X {...ICON} />}
        onClick={() => {
          select(doc.id, NO_SELECTION);
        }}
      />
    </div>
  );
}
