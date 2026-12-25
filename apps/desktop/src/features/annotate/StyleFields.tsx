import { useId } from "react";
import { useTranslation } from "react-i18next";
import { ColorPicker } from "@/components/ui/ColorPicker";
import { SegmentedControl } from "@/components/ui/SegmentedControl";
import { Select } from "@/components/ui/Select";
import { Slider } from "@/components/ui/Slider";
import { colorsFor, type AnnotationStyle, type StyleField } from "@/lib/annotationStyle";
import type { LineEnding, TextAlign, TextFont } from "@/lib/ipc";
import {
  HIGHLIGHT_COLORS,
  MARK_COLOR_CLASSES,
  MARK_COLOR_VALUES,
  namedColor,
  type MarkColor,
} from "@/lib/markColors";

const WIDTHS = [0.5, 1, 2, 3, 4, 6, 8, 12];
const FONT_SIZES = [8, 9, 10, 11, 12, 14, 16, 18, 24, 36, 48, 72];
const FONTS: readonly TextFont[] = ["sans", "serif", "mono"];
const ALIGNMENTS: readonly TextAlign[] = ["left", "center", "right"];
const ENDINGS: readonly LineEnding[] = [
  "none",
  "openArrow",
  "closedArrow",
  "circle",
  "square",
  "diamond",
  "butt",
  "slash",
  "reverseOpenArrow",
  "reverseClosedArrow",
];
const LABEL = "text-label font-medium text-ink-muted";

export interface StyleFieldsProps {
  /** What the style belongs to, e.g. "Highlight". */
  name: string;
  style: AnnotationStyle;
  /** The parts of the style that can be changed. */
  fields: readonly StyleField[];
  palette: "light" | "pen";
  /** Text boxes can go without a border. */
  borderOptional: boolean;
  onChange: (patch: Partial<AnnotationStyle>) => void;
}

/** The numbers offered, with the current one when it isn't among them. */
function withCurrent(values: readonly number[], current: number): string[] {
  const all = new Set([...values, Math.round(current * 100) / 100]);
  return [...all].sort((a, b) => a - b).map(String);
}

/** The controls for how an annotation looks. */
export function StyleFields({
  name,
  style,
  fields,
  palette,
  borderOptional,
  onChange,
}: StyleFieldsProps) {
  const { t } = useTranslation();
  const id = useId();
  const has = (field: StyleField) => fields.includes(field);
  const swatch = (color: MarkColor) => ({
    value: color,
    label: t(`annotate.colors.${color}`),
    className: MARK_COLOR_CLASSES[color],
  });
  const endings = ENDINGS.map((value) => ({ value, label: t(`annotate.endings.${value}`) }));

  return (
    <div className="flex flex-col gap-4">
      {has("color") ? (
        <div className="flex flex-col gap-2">
          <span className={LABEL}>{t("annotate.color")}</span>
          <ColorPicker
            label={t("annotate.colorOf", { name })}
            value={namedColor(style.color)}
            options={colorsFor(palette).map(swatch)}
            onValueChange={(color) => {
              onChange({ color: MARK_COLOR_VALUES[color] });
            }}
          />
        </div>
      ) : null}
      {has("fill") ? (
        <div className="flex flex-col gap-2">
          <span className={LABEL}>{t("annotate.fill")}</span>
          <ColorPicker<MarkColor | "none">
            label={t("annotate.fillOf", { name })}
            value={style.fill ? namedColor(style.fill) : "none"}
            options={[
              {
                value: "none",
                label: t("annotate.noFill"),
                className:
                  "bg-linear-to-br from-surface from-45% via-danger via-50% to-surface to-55%",
              },
              ...HIGHLIGHT_COLORS.map(swatch),
            ]}
            onValueChange={(color) => {
              onChange({ fill: color === "none" ? null : MARK_COLOR_VALUES[color] });
            }}
          />
        </div>
      ) : null}
      {has("font") ? (
        <div className="flex items-end gap-2">
          <label className="flex min-w-0 flex-1 flex-col gap-1.5" htmlFor={`${id}-font`}>
            <span className={LABEL}>{t("annotate.font")}</span>
            <Select
              id={`${id}-font`}
              value={style.font}
              options={FONTS.map((value) => ({ value, label: t(`annotate.fonts.${value}`) }))}
              onValueChange={(font) => {
                onChange({ font });
              }}
            />
          </label>
          <label className="flex flex-col gap-1.5" htmlFor={`${id}-size`}>
            <span className={LABEL}>{t("annotate.fontSize")}</span>
            <Select
              id={`${id}-size`}
              value={String(Math.round(style.fontSize * 100) / 100)}
              options={withCurrent(FONT_SIZES, style.fontSize).map((value) => ({
                value,
                label: value,
              }))}
              onValueChange={(size) => {
                onChange({ fontSize: Number(size) });
              }}
            />
          </label>
        </div>
      ) : null}
      {has("align") ? (
        <div className="flex flex-col items-start gap-1.5">
          <span className={LABEL}>{t("annotate.align")}</span>
          <SegmentedControl
            label={t("annotate.align")}
            value={style.align}
            options={ALIGNMENTS.map((value) => ({ value, label: t(`annotate.aligns.${value}`) }))}
            onValueChange={(align) => {
              onChange({ align });
            }}
          />
        </div>
      ) : null}
      {has("width") ? (
        <label className="flex items-center justify-between gap-2" htmlFor={`${id}-width`}>
          <span className={LABEL}>{t(borderOptional ? "annotate.border" : "annotate.width")}</span>
          <Select
            id={`${id}-width`}
            value={String(Math.round(style.width * 100) / 100)}
            options={withCurrent(borderOptional ? [0, ...WIDTHS] : WIDTHS, style.width).map(
              (value) => ({
                value,
                label: value === "0" ? t("annotate.noBorder") : t("annotate.points", { value }),
              }),
            )}
            onValueChange={(width) => {
              onChange({ width: Number(width) });
            }}
          />
        </label>
      ) : null}
      {has("endings") ? (
        <div className="flex gap-2">
          <label className="flex min-w-0 flex-1 flex-col gap-1.5" htmlFor={`${id}-start`}>
            <span className={LABEL}>{t("annotate.startEnding")}</span>
            <Select
              id={`${id}-start`}
              value={style.startEnding}
              options={endings}
              onValueChange={(startEnding) => {
                onChange({ startEnding });
              }}
            />
          </label>
          <label className="flex min-w-0 flex-1 flex-col gap-1.5" htmlFor={`${id}-end`}>
            <span className={LABEL}>{t("annotate.endEnding")}</span>
            <Select
              id={`${id}-end`}
              value={style.endEnding}
              options={endings}
              onValueChange={(endEnding) => {
                onChange({ endEnding });
              }}
            />
          </label>
        </div>
      ) : null}
      {has("opacity") ? (
        <Slider
          label={t("annotate.opacity")}
          value={Math.round(style.opacity * 100)}
          min={10}
          max={100}
          step={5}
          format={(percent) => t("zoom.percent", { percent })}
          onValueCommit={(percent) => {
            onChange({ opacity: percent / 100 });
          }}
        />
      ) : null}
    </div>
  );
}
