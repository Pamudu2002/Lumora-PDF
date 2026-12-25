import { useId } from "react";
import { useTranslation } from "react-i18next";
import { Checkbox } from "@/components/ui/Checkbox";
import { CommitField } from "@/components/ui/CommitField";
import { Select } from "@/components/ui/Select";
import type { FieldFormat, Negative, Separators } from "@/lib/ipc";

const TYPES: readonly FieldFormat["type"][] = ["plain", "number", "percent", "date", "mask"];
const DECIMALS = ["0", "1", "2", "3", "4"] as const;
const SEPARATORS: readonly Separators[] = [
  "commaPoint",
  "point",
  "pointComma",
  "comma",
  "apostrophePoint",
];
/** A number written with each kind of separators. */
const EXAMPLES: Record<Separators, string> = {
  commaPoint: "1,234.56",
  point: "1234.56",
  pointComma: "1.234,56",
  comma: "1234,56",
  apostrophePoint: "1'234.56",
};
const NEGATIVES: readonly Negative[] = ["minus", "red", "parentheses", "redParentheses"];
const DATES = ["dd/mm/yyyy", "mm/dd/yyyy", "yyyy-mm-dd", "d mmm yyyy", "mmmm d, yyyy", "HH:MM"];

/** What a format starts with when it is chosen. */
const STARTS: Record<FieldFormat["type"], FieldFormat> = {
  plain: { type: "plain" },
  number: {
    type: "number",
    decimals: 2,
    separators: "commaPoint",
    negative: "minus",
    currency: "",
    currencyFirst: true,
  },
  percent: { type: "percent", decimals: 0, separators: "commaPoint" },
  date: { type: "date", pattern: "dd/mm/yyyy" },
  mask: { type: "mask", pattern: "(999) 999-9999" },
};

export interface FormatFieldsProps {
  format: FieldFormat;
  onChange: (format: FieldFormat) => void;
}

/** How the text of a field is checked and shown. */
export function FormatFields({ format, onChange }: FormatFieldsProps) {
  const { t } = useTranslation();
  const id = useId();
  const row = "flex items-center justify-between gap-2";
  const label = "text-label font-medium text-ink-muted";
  return (
    <>
      <label className="flex flex-col gap-1.5" htmlFor={`${id}-type`}>
        <span className={label}>{t("forms.format")}</span>
        <Select
          id={`${id}-type`}
          value={format.type}
          options={TYPES.map((value) => ({ value, label: t(`forms.formatTypes.${value}`) }))}
          onValueChange={(type) => {
            if (type !== format.type) onChange(STARTS[type]);
          }}
        />
      </label>
      {format.type === "number" || format.type === "percent" ? (
        <>
          <label className={row} htmlFor={`${id}-decimals`}>
            <span className={label}>{t("forms.decimals")}</span>
            <Select
              id={`${id}-decimals`}
              value={String(format.decimals)}
              options={[...new Set([...DECIMALS, String(format.decimals)])].map((value) => ({
                value,
                label: value,
              }))}
              onValueChange={(decimals) => {
                onChange({ ...format, decimals: Number(decimals) });
              }}
            />
          </label>
          <label className={row} htmlFor={`${id}-separators`}>
            <span className={label}>{t("forms.separators")}</span>
            <Select
              id={`${id}-separators`}
              value={format.separators}
              options={SEPARATORS.map((value) => ({ value, label: EXAMPLES[value] }))}
              onValueChange={(separators) => {
                onChange({ ...format, separators });
              }}
            />
          </label>
        </>
      ) : null}
      {format.type === "number" ? (
        <>
          <label className={row} htmlFor={`${id}-negative`}>
            <span className={label}>{t("forms.negative")}</span>
            <Select
              id={`${id}-negative`}
              value={format.negative}
              options={NEGATIVES.map((value) => ({ value, label: t(`forms.negatives.${value}`) }))}
              onValueChange={(negative) => {
                onChange({ ...format, negative });
              }}
            />
          </label>
          <CommitField
            label={t("forms.currency")}
            value={format.currency}
            onCommit={(currency) => {
              onChange({ ...format, currency });
            }}
          />
          <Checkbox
            label={t("forms.currencyFirst")}
            checked={format.currencyFirst}
            disabled={format.currency === ""}
            onCheckedChange={(currencyFirst) => {
              onChange({ ...format, currencyFirst });
            }}
          />
        </>
      ) : null}
      {format.type === "date" ? (
        <label className={row} htmlFor={`${id}-date`}>
          <span className={label}>{t("forms.pattern")}</span>
          <Select
            id={`${id}-date`}
            value={format.pattern}
            options={[...new Set([...DATES, format.pattern])].map((value) => ({
              value,
              label: value,
            }))}
            onValueChange={(pattern) => {
              onChange({ type: "date", pattern });
            }}
          />
        </label>
      ) : null}
      {format.type === "mask" ? (
        <>
          <CommitField
            label={t("forms.pattern")}
            value={format.pattern}
            onCommit={(pattern) => {
              if (pattern.trim() !== "") onChange({ type: "mask", pattern });
            }}
          />
          <p className="m-0 text-caption text-ink-muted">{t("forms.maskHint")}</p>
        </>
      ) : null}
    </>
  );
}
