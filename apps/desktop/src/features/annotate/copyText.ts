import { i18n } from "@/i18n";
import { getTextUnder, type Annotation } from "@/lib/ipc";
import { useDocumentsStore } from "@/stores/documents";

/** Whether an annotation has text to copy: what it marks, or what is written in it. */
export function hasText({ kind, contents }: Annotation): boolean {
  return kind.type === "markup" || contents.trim() !== "";
}

/** Copies the text an annotation marks, or what is written in it. */
export async function copyText(docId: number, annotation: Annotation): Promise<void> {
  const { kind, page, contents } = annotation;
  try {
    const marked = kind.type === "markup" ? await getTextUnder(docId, page, kind.rects) : "";
    await navigator.clipboard.writeText(marked || contents);
  } catch {
    useDocumentsStore.getState().reportFailure(docId, i18n.t("editErrors.copy"));
  }
}
