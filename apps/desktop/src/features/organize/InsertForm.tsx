import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import type { OpenDocument, PageEdit, PageSize } from "@/lib/ipc";
import { parsePageRange } from "@/lib/pageRange";
import { useOrganizeStore, useSelectedPages, type Insertion } from "@/stores/organize";
import { BlankPageFields } from "./BlankPageFields";
import { InsertPlace } from "./InsertPlace";
import { PdfPagesFields, type PdfPages } from "./PdfPagesFields";

export interface InsertFormProps {
  doc: OpenDocument;
  insertion: Insertion;
  onClose: () => void;
}

/** The fields of the insert dialog. */
export function InsertForm({ doc, insertion, onClose }: InsertFormProps) {
  const { t } = useTranslation();
  const selected = useSelectedPages(doc.id);
  const { pageCount } = doc.info;
  // After the selected pages, or at the end.
  const [before, setBefore] = useState<number | null>((selected.at(-1) ?? pageCount - 1) + 1);
  const neighbor = Math.max(0, (before ?? pageCount) - 1);
  const [blank, setBlank] = useState<PageSize | null>(null);
  const [pdf, setPdf] = useState<PdfPages | null>(null);
  const [busy, setBusy] = useState(false);
  const edit = useOrganizeStore((s) => s.edit);

  const change = (): PageEdit | null => {
    if (before === null) return null;
    switch (insertion.kind) {
      case "blank": {
        const size = blank ?? doc.pageSizes[neighbor];
        return size ? { type: "insertBlank", before, ...size } : null;
      }
      case "pictures":
        return { type: "insertPictures", before, paths: insertion.paths };
      case "pdf": {
        if (!pdf) return null;
        const pages = pdf.range === null ? null : parsePageRange(pdf.range, pdf.pageCount);
        if (pdf.range !== null && !pages) return null;
        return {
          type: "insertPdf",
          before,
          path: insertion.path,
          password: pdf.password,
          pages,
        };
      }
    }
  };
  const next = change();
  const count =
    next?.type === "insertPdf"
      ? (next.pages?.length ?? pdf?.pageCount ?? 1)
      : next?.type === "insertPictures"
        ? next.paths.length
        : 1;

  return (
    <form
      className="flex min-h-0 flex-col"
      onSubmit={(e) => {
        e.preventDefault();
        if (!next || busy) return;
        setBusy(true);
        void edit(doc.id, next).then(onClose);
      }}
    >
      <div className="flex min-h-0 flex-col gap-4 overflow-y-auto px-5 pb-4">
        {insertion.kind === "blank" ? (
          <BlankPageFields neighbor={neighbor} size={blank} onSizeChange={setBlank} />
        ) : null}
        {insertion.kind === "pictures" ? (
          <p className="m-0 text-body text-ink-muted">
            {t("insertPages.pictures", { count: insertion.paths.length })}
          </p>
        ) : null}
        {insertion.kind === "pdf" ? (
          <PdfPagesFields path={insertion.path} value={pdf} onValueChange={setPdf} />
        ) : null}
        <InsertPlace pageCount={pageCount} before={before} onBeforeChange={setBefore} />
      </div>
      <div className="flex justify-end gap-2 border-t border-line px-5 py-3">
        <Button onClick={onClose}>{t("insertPages.cancel")}</Button>
        <Button type="submit" variant="primary" disabled={!next || busy}>
          {t("insertPages.insert", { count })}
        </Button>
      </div>
    </form>
  );
}
