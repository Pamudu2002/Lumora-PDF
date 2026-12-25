import { useTranslation } from "react-i18next";
import { useOrganizeStore } from "@/stores/organize";
import { CELL_WIDTHS } from "./gridLayout";

/** The slider for how large pages are shown in the grid. */
export function ThumbnailSize() {
  const { t } = useTranslation();
  const step = useOrganizeStore((s) => s.thumbnailStep);
  const setStep = useOrganizeStore((s) => s.setThumbnailStep);
  return (
    <label className="flex items-center gap-3 pr-2 text-label text-ink-muted">
      {t("organize.thumbnailSize")}
      <input
        type="range"
        min={0}
        max={CELL_WIDTHS.length - 1}
        value={step}
        aria-valuetext={t("organize.thumbnailStep", { step: step + 1, count: CELL_WIDTHS.length })}
        className="m-0 w-30 cursor-pointer accent-brand"
        onChange={(e) => {
          setStep(Number(e.target.value));
        }}
      />
    </label>
  );
}
