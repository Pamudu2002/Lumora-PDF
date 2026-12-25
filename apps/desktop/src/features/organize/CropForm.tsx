import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { Select } from "@/components/ui/Select";
import type { Margins, OpenDocument } from "@/lib/ipc";
import { useOrganizeStore, useSelectedPages } from "@/stores/organize";
import { useDocView } from "@/stores/viewer";
import { CropPreview } from "./CropPreview";
import { MM_PER_POINT, NO_MARGINS, isUncropped, withMargin } from "./cropBox";
import { selectAll } from "./selection";

type Target = "page" | "selected" | "all";
const SIDES = ["top", "left", "right", "bottom"] as const;

export interface CropFormProps {
  doc: OpenDocument;
  onClose: () => void;
}

/** The page with its crop area, the same as numbers, and which pages to crop. */
export function CropForm({ doc, onClose }: CropFormProps) {
  const { t } = useTranslation();
  const { currentPage } = useDocView(doc.id);
  const selected = useSelectedPages(doc.id);
  const edit = useOrganizeStore((s) => s.edit);
  const { pageCount } = doc.info;
  const page = selected[0] ?? Math.min(currentPage, pageCount - 1);
  const [margins, setMargins] = useState<Margins>(NO_MARGINS);
  const [target, setTarget] = useState<Target>(selected.length > 0 ? "selected" : "all");
  const [busy, setBusy] = useState(false);
  const size = doc.pageSizes[page];
  if (!size) return null;

  const apply = async (wanted: Margins | null) => {
    setBusy(true);
    const pages =
      target === "page" ? [page] : target === "selected" ? selected : selectAll(pageCount).pages;
    await edit(doc.id, { type: "crop", pages: [...pages], margins: wanted });
    onClose();
  };
  const targets = [
    { value: "page" as const, label: t("crop.thisPage", { page: page + 1 }) },
    ...(selected.length > 1
      ? [{ value: "selected" as const, label: t("crop.selected", { count: selected.length }) }]
      : []),
    { value: "all" as const, label: t("crop.all", { count: pageCount }) },
  ];

  return (
    <form
      // Dragging gives fractions of a millimetre, which number fields count as invalid.
      noValidate
      className="flex min-h-0 flex-col"
      onSubmit={(e) => {
        e.preventDefault();
        if (!busy && !isUncropped(margins)) void apply(margins);
      }}
    >
      <div className="grid min-h-0 grid-cols-[1fr_170px] gap-5 overflow-y-auto px-5 pb-4">
        <CropPreview doc={doc} page={page} margins={margins} onMarginsChange={setMargins} />
        <div className="flex flex-col gap-3">
          {SIDES.map((side) => (
            <label
              key={side}
              className="flex flex-col gap-1.5 text-label font-medium text-ink-muted"
            >
              {t(`crop.${side}`)}
              <input
                type="number"
                min={0}
                step={1}
                value={Math.round(margins[side] * MM_PER_POINT * 10) / 10}
                className="h-control rounded-md border border-line-strong bg-surface px-3 text-body text-ink tabular-nums outline-none focus:border-focus"
                onChange={(e) => {
                  const points = Number(e.target.value) / MM_PER_POINT;
                  setMargins(withMargin(margins, side, points, size));
                }}
              />
            </label>
          ))}
          <div className="flex flex-col gap-1.5">
            <span className="text-label font-medium text-ink-muted">{t("crop.applyTo")}</span>
            <Select
              label={t("crop.applyTo")}
              value={target === "selected" && selected.length < 2 ? "page" : target}
              className="h-control"
              options={targets}
              onValueChange={setTarget}
            />
          </div>
        </div>
      </div>
      <div className="flex gap-2 border-t border-line px-5 py-3">
        <Button variant="ghost" disabled={busy} onClick={() => void apply(null)}>
          {t("crop.reset")}
        </Button>
        <span className="flex-1" />
        <Button onClick={onClose}>{t("crop.cancel")}</Button>
        <Button type="submit" variant="primary" disabled={busy || isUncropped(margins)}>
          {t("crop.crop")}
        </Button>
      </div>
    </form>
  );
}
