import { styleOf } from "@/lib/annotationStyle";
import type { Annotation } from "@/lib/ipc";
import { useAnnotateStore } from "@/stores/annotate";
import { useUiStore } from "@/stores/ui";

/** Starts writing in an annotation: notes and text boxes on the page, others in the panel. */
export function openEditor(docId: number, annotation: Annotation): void {
  const { select, setEditor, setCommentFocus } = useAnnotateStore.getState();
  const { id, page, kind, rect, contents, editable } = annotation;
  select({ docId, page, id });
  if (!editable) return;
  if (kind.type === "note" || kind.type === "freeText") {
    const style = styleOf(annotation);
    setEditor({ docId, page, kind: kind.type, id, rect, style, text: contents });
  } else {
    useUiStore.getState().setPropertiesOpen(true);
    setCommentFocus(true);
  }
}
