import { i18n } from "@/i18n";
import type { FormField } from "@/lib/ipc";

/** What a field takes, for text that didn't fit. */
export function fieldHint({ format, range, kind }: FormField): string {
  const { t } = i18n;
  if (range) {
    const [low, high] = range.map((n) => (n !== null && Math.abs(n) < 1e15 ? n : null));
    if (low != null && high != null) return t("forms.invalid.between", { low, high });
    if (low != null) return t("forms.invalid.atLeast", { low });
    if (high != null) return t("forms.invalid.atMost", { high });
  }
  switch (format.type) {
    case "number":
      return t("forms.invalid.number");
    case "percent":
      return t("forms.invalid.percent");
    case "date":
      return t("forms.invalid.date", { pattern: format.pattern });
    case "mask":
      return t("forms.invalid.mask", { pattern: format.pattern });
    default:
      return kind.type === "dropdown" ? t("forms.invalid.choice") : t("forms.invalid.other");
  }
}
