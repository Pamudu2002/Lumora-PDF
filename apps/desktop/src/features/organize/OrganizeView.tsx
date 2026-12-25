import { useTranslation } from "react-i18next";
import type { OpenDocument } from "@/lib/ipc";
import { CompressDialog } from "./CompressDialog";
import { CropDialog } from "./CropDialog";
import { InsertDialog } from "./InsertDialog";
import { PageGrid } from "./PageGrid";
import { SelectionBar } from "./SelectionBar";
import { SplitDialog } from "./SplitDialog";

export interface OrganizeViewProps {
  doc: OpenDocument;
}

/** The Organize screen: all pages in a grid, what to do with the selected ones, and hints. */
export function OrganizeView({ doc }: OrganizeViewProps) {
  const { t } = useTranslation();
  return (
    <div className="flex min-w-0 flex-1 flex-col">
      <main className="relative min-h-0 flex-1">
        <PageGrid doc={doc} />
        <SelectionBar doc={doc} />
      </main>
      <footer className="flex h-7 flex-none items-center gap-4 border-t border-line bg-surface-sunken px-4 text-caption text-ink-muted">
        <span>{t("viewer.pageCount", { count: doc.info.pageCount })}</span>
        <span className="min-w-0 flex-1 truncate">{t("organize.hint")}</span>
        <span>{t("organize.saveHint")}</span>
      </footer>
      <InsertDialog doc={doc} />
      <SplitDialog doc={doc} />
      <CropDialog doc={doc} />
      <CompressDialog doc={doc} />
    </div>
  );
}
