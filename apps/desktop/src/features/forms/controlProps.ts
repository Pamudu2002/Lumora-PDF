import type { CSSProperties } from "react";
import { cn } from "@/lib/cn";
import { isMissing, type PlacedField } from "@/lib/formFields";
import { cssColor } from "@/lib/markColors";
import { PDF_FONTS } from "@/lib/pdfFonts";

export interface FieldControlProps extends PlacedField {
  docId: number;
  /** CSS px per display point. */
  scale: number;
  /** Whether the Tab key stops here. */
  isStop: boolean;
  /** Shows where the field is. */
  highlight: boolean;
  /** Page dark mode: multiply blending would hide the highlight. */
  dark: boolean;
}

/** Height of a line of text, relative to its size. The engine uses the same. */
const LINE_HEIGHT = 1.2;
/** Text sizes for fields that fit their text, in points. */
const SMALLEST = 4;
const USUAL_IN_LINES = 12;
/** Space around the text, in points. */
const PADDING = 2;

/** The look of a field on the page: only a tint while it shows what is drawn there, or a real
 * field over it (`open`). */
export function fieldClasses(
  { field, highlight, dark }: Pick<FieldControlProps, "field" | "highlight" | "dark">,
  open: boolean,
  invalid = false,
): string {
  return cn(
    "pointer-events-auto absolute inset-0 m-0 size-full rounded-[2px] border border-solid outline-none",
    "focus-visible:border-field-focus focus-visible:shadow-[0_0_0_1px_var(--field-focus)]",
    "has-focus-visible:shadow-[0_0_0_1px_var(--field-focus)]",
    open
      ? cn(invalid ? "border-pen-red" : "border-field-focus", "bg-paper")
      : cn(
          "text-transparent",
          highlight ? (dark ? "bg-field/15" : "bg-field mix-blend-multiply") : "bg-transparent",
          highlight
            ? isMissing(field)
              ? "border-pen-red"
              : "border-field-line"
            : "border-transparent hover:border-field-line",
        ),
  );
}

/** How the text of a field is set, so it doesn't jump when the page is drawn with it. */
export function textStyle(
  { field, widget, scale }: Pick<FieldControlProps, "field" | "widget" | "scale">,
  open: boolean,
): CSSProperties {
  const { font, fontSize, align, color } = field.style;
  const oneLine = Math.max(SMALLEST, (widget.rect.height - PADDING) / LINE_HEIGHT);
  const several = field.kind.type === "text" && field.kind.multiline;
  const fitted =
    several || field.kind.type === "list" ? Math.min(USUAL_IN_LINES, oneLine) : oneLine;
  return {
    fontFamily: PDF_FONTS[font],
    fontSize: (fontSize || fitted) * scale,
    lineHeight: LINE_HEIGHT,
    textAlign: align,
    padding: `0 ${PADDING * scale}px`,
    ...(open ? { color: cssColor(color) } : {}),
  };
}
