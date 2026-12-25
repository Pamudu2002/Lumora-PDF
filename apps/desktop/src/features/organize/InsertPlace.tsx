import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Select } from "@/components/ui/Select";
import { TextField } from "@/components/ui/TextField";

type Place = "start" | "after" | "end";

export interface InsertPlaceProps {
  pageCount: number;
  /** The page that new ones go in front of; null while the page number isn't valid. */
  before: number | null;
  onBeforeChange: (before: number | null) => void;
}

/** Where new pages go: at the start, after a page or at the end. */
export function InsertPlace({ pageCount, before, onBeforeChange }: InsertPlaceProps) {
  const { t } = useTranslation();
  const [place, setPlace] = useState<Place>(() =>
    before === 0 ? "start" : before === pageCount ? "end" : "after",
  );
  const [text, setText] = useState(() => String(Math.max(1, before ?? 1)));
  const valid = (value: string) => {
    const page = Number(value);
    return /^\d+$/.test(value.trim()) && page >= 1 && page <= pageCount ? page : null;
  };

  return (
    <div className="flex flex-col gap-1.5">
      <span className="text-label font-medium text-ink-muted">{t("insertPages.where")}</span>
      <div className="flex items-start gap-2">
        <Select
          label={t("insertPages.where")}
          value={place}
          className="h-control flex-1"
          options={[
            { value: "start", label: t("insertPages.atStart") },
            { value: "after", label: t("insertPages.after") },
            { value: "end", label: t("insertPages.atEnd") },
          ]}
          onValueChange={(next) => {
            setPlace(next);
            onBeforeChange(next === "start" ? 0 : next === "end" ? pageCount : valid(text));
          }}
        />
        {place === "after" ? (
          <TextField
            label={t("insertPages.pageNumber", { count: pageCount })}
            hideLabel
            inputMode="numeric"
            className="w-24 tabular-nums"
            value={text}
            aria-invalid={valid(text) === null || undefined}
            onValueChange={(value) => {
              setText(value);
              onBeforeChange(valid(value));
            }}
          />
        ) : null}
      </div>
    </div>
  );
}
