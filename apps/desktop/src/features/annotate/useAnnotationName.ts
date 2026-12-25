import { useTranslation } from "react-i18next";
import type { AnnotationKind } from "@/lib/ipc";
import { nameOfKind } from "./tools";

/** What an annotation is called in the UI, e.g. "Highlight". */
export function useAnnotationName(kind: AnnotationKind): string {
  const { t } = useTranslation();
  return t(`annotate.${nameOfKind(kind)}`);
}
