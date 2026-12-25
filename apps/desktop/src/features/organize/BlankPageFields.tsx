import { useState } from "react";
import { useTranslation } from "react-i18next";
import { SegmentedControl } from "@/components/ui/SegmentedControl";
import { Select } from "@/components/ui/Select";
import { PAPER_SIZES } from "@/lib/format";
import type { PageSize } from "@/lib/ipc";

const SAME = "same";

export interface BlankPageFieldsProps {
  /** The page the new one goes next to. */
  neighbor: number;
  /** Null for the size of the neighbor. */
  size: PageSize | null;
  onSizeChange: (size: PageSize | null) => void;
}

/** The size of a new, empty page. */
export function BlankPageFields({ neighbor, size, onSizeChange }: BlankPageFieldsProps) {
  const { t } = useTranslation();
  const [paper, setPaper] = useState<string>(SAME);
  const landscape = size !== null && size.widthPt > size.heightPt;
  const choose = (name: string, turned: boolean) => {
    const found = PAPER_SIZES.find((p) => p.name === name);
    if (!found) onSizeChange(null);
    else if (turned) onSizeChange({ widthPt: found.h, heightPt: found.w });
    else onSizeChange({ widthPt: found.w, heightPt: found.h });
  };
  return (
    <div className="flex flex-col gap-1.5">
      <span className="text-label font-medium text-ink-muted">{t("insertPages.size")}</span>
      <div className="flex items-center gap-2">
        <Select
          label={t("insertPages.size")}
          value={paper}
          className="h-control flex-1"
          options={[
            { value: SAME, label: t("insertPages.sameSize", { page: neighbor + 1 }) },
            ...PAPER_SIZES.map(({ name }) => ({ value: name, label: name })),
          ]}
          onValueChange={(name) => {
            setPaper(name);
            choose(name, landscape);
          }}
        />
        {size ? (
          <SegmentedControl
            label={t("insertPages.orientation")}
            value={landscape ? "landscape" : "portrait"}
            options={[
              { value: "portrait", label: t("insertPages.portrait") },
              { value: "landscape", label: t("insertPages.landscape") },
            ]}
            onValueChange={(next) => {
              choose(paper, next === "landscape");
            }}
          />
        ) : null}
      </div>
    </div>
  );
}
