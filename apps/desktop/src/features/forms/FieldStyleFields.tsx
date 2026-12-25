import { useId } from "react";
import { useTranslation } from "react-i18next";
import { ColorPicker } from "@/components/ui/ColorPicker";
import { SegmentedControl } from "@/components/ui/SegmentedControl";
import { Select } from "@/components/ui/Select";
import type { Color, FieldStyle, TextAlign, TextFont } from "@/lib/ipc";
import {
  HIGHLIGHT_COLORS,
  MARK_COLOR_CLASSES,
  MARK_COLOR_VALUES,
  PEN_COLORS,
  namedColor,
  type MarkColor,
} from "@/lib/markColors";

const FONTS: readonly TextFont[] = ["sans", "serif", "mono"];
const SIZES = [0, 6, 8, 9, 10, 11, 12, 14, 16, 18, 24];
const ALIGNMENTS: readonly TextAlign[] = ["left", "center", "right"];
const LABEL = "text-label font-medium text-ink-muted";

export interface FieldStyleFieldsProps {
  style: FieldStyle;
  /** False for checkboxes and radio buttons, which show a mark. */
  hasText: boolean;
  onChange: (style: FieldStyle) => void;
}

/** The controls for how a field looks. */
export function FieldStyleFields({ style, hasText, onChange }: FieldStyleFieldsProps) {
  const { t } = useTranslation();
  const id = useId();
  const change = (patch: Partial<FieldStyle>) => {
    onChange({ ...style, ...patch });
  };
  const size = Math.round(style.fontSize * 100) / 100;
  const sizes = [...new Set([...SIZES, size])].sort((a, b) => a - b);

  const colors = (
    name: "textColor" | "borderColor" | "fillColor",
    value: Color | null,
    offered: readonly MarkColor[],
    set: (color: Color | null) => void,
  ) => (
    <div className="flex flex-col gap-2">
      <span className={LABEL}>{t(`forms.${name}`)}</span>
      <ColorPicker<MarkColor | "none">
        label={t(`forms.${name}`)}
        value={value ? namedColor(value) : "none"}
        options={[
          ...(name === "textColor"
            ? []
            : [
                {
                  value: "none" as const,
                  label: t("forms.noColor"),
                  className:
                    "bg-linear-to-br from-surface from-45% via-danger via-50% to-surface to-55%",
                },
              ]),
          ...offered.map((color) => ({
            value: color,
            label: t(`annotate.colors.${color}`),
            className: MARK_COLOR_CLASSES[color],
          })),
        ]}
        onValueChange={(color) => {
          set(color === "none" ? null : MARK_COLOR_VALUES[color]);
        }}
      />
    </div>
  );

  return (
    <>
      {hasText ? (
        <>
          <div className="flex items-end gap-2">
            <label className="flex min-w-0 flex-1 flex-col gap-1.5" htmlFor={`${id}-font`}>
              <span className={LABEL}>{t("annotate.font")}</span>
              <Select
                id={`${id}-font`}
                value={style.font}
                options={FONTS.map((value) => ({ value, label: t(`annotate.fonts.${value}`) }))}
                onValueChange={(font) => {
                  change({ font });
                }}
              />
            </label>
            <label className="flex flex-col gap-1.5" htmlFor={`${id}-size`}>
              <span className={LABEL}>{t("annotate.fontSize")}</span>
              <Select
                id={`${id}-size`}
                value={String(size)}
                options={sizes.map((value) => ({
                  value: String(value),
                  label: value === 0 ? t("forms.fitText") : String(value),
                }))}
                onValueChange={(value) => {
                  change({ fontSize: Number(value) });
                }}
              />
            </label>
          </div>
          <div className="flex flex-col items-start gap-1.5">
            <span className={LABEL}>{t("annotate.align")}</span>
            <SegmentedControl
              label={t("annotate.align")}
              value={style.align}
              options={ALIGNMENTS.map((value) => ({
                value,
                label: t(`annotate.aligns.${value}`),
              }))}
              onValueChange={(align) => {
                change({ align });
              }}
            />
          </div>
        </>
      ) : null}
      {colors("textColor", style.color, PEN_COLORS, (color) => {
        if (color) change({ color });
      })}
      {colors("borderColor", style.border, PEN_COLORS, (border) => {
        change({ border });
      })}
      {colors("fillColor", style.fill, HIGHLIGHT_COLORS, (fill) => {
        change({ fill });
      })}
    </>
  );
}
